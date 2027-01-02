// The web view's GL (W3, docs/webb/W3.md): the core's GL interface, the one
// the window's GPU path draws with (vy-render's gles::Gl), on the browser's
// WebGL 2. The core imports one function per call of the interface, from
// the module `webgl` (tools/webb-prov/src/webgl.rs); each makes the WebGL 2
// call of its name, with the same arguments. Nothing is queued, put
// together or interpreted here: the core decides every call.
//
// WebGL's objects are kept in a table under numbers, never 0, which the core
// holds as GL's own names; 0 is "none". Bytes are read and written in the
// core's memory where they are. It runs in the Worker, on the canvas
// viewer.mjs moved there (transferControlToOffscreen).

const FLOAT = 0x1406;
const HALF_FLOAT = 0x140b;
const INT = 0x1404;
const UNSIGNED_INT = 0x1405;
const SHORT = 0x1402;
const UNSIGNED_SHORT = 0x1403;

/**
 * The WebGL 2 context of `canvas` (an OffscreenCanvas), as the window's GL
 * path wants its default framebuffer: no alpha, depth, stencil or
 * multisampling of its own (it draws the 3D layer multisampled into a
 * framebuffer of its own), and float framebuffers (EXT_color_buffer_float)
 * for linear light. null where the browser gives no WebGL 2.
 */
export function openGl(canvas) {
  const gl = canvas.getContext('webgl2', {
    alpha: false,
    depth: false,
    stencil: false,
    antialias: false,
    premultipliedAlpha: true,
    preserveDrawingBuffer: false,
    powerPreference: 'high-performance',
  });
  if (!gl) return null;
  // Without it the GL path says a framebuffer of floats is not to be had
  // (GlError::Unsupported), and a layer in linear light is drawn by the CPU.
  gl.getExtension('EXT_color_buffer_float');
  return gl;
}

/** What draws on `gl`, as the browser names it: the card, or that there is none. */
export function cardName(gl) {
  const ext = gl.getExtension('WEBGL_debug_renderer_info');
  return String(gl.getParameter(ext ? ext.UNMASKED_RENDERER_WEBGL : gl.RENDERER));
}

/**
 * What the card takes to draw (`?fart`): around(draw) draws and returns what
 * draw() does; ms() is the card's time for the last drawing it has answered
 * for, null where the browser does not say. Nothing waits for the card.
 */
export function cardClock(gl) {
  const ext = gl.getExtension('EXT_disjoint_timer_query_webgl2');
  const asked = [];
  let last = null;
  return {
    around(draw) {
      while (asked.length > 0 && gl.getQueryParameter(asked[0], gl.QUERY_RESULT_AVAILABLE)) {
        const q = asked.shift();
        if (!gl.getParameter(ext.GPU_DISJOINT_EXT)) last = gl.getQueryParameter(q, gl.QUERY_RESULT) / 1e6;
        gl.deleteQuery(q);
      }
      const q = ext && asked.length < 4 ? gl.createQuery() : null;
      if (q) gl.beginQuery(ext.TIME_ELAPSED_EXT, q);
      try {
        return draw();
      } finally {
        if (q) {
          gl.endQuery(ext.TIME_ELAPSED_EXT);
          asked.push(q);
        }
      }
    },
    ms: () => last,
  };
}

/** So long a picture waits for the card at the most. */
const CARD_MS = 1000;

/**
 * The pictures the card has been given and is not done with. A browser takes
 * three or four of them at once and then stands still until they are drawn:
 * the page's clock goes a little, a little and far, and what moves jumps. So
 * the next picture is not begun before the card has come to the last one,
 * nor much sooner after that than they come: some say of two that they are
 * done when both are. What the user did is also seen sooner. A card in time
 * is never waited for, and one that is not always has a picture to draw.
 */
export function cardQueue(gl, now = () => performance.now(), wait = (go) => setTimeout(go, 1)) {
  const left = [];
  // Of the last pictures, when each began and whether the card was behind.
  const last = [];
  const behind = () => {
    while (left.length > 0 && gl.getSyncParameter(left[0], gl.SYNC_STATUS) !== gl.UNSIGNALED) gl.deleteSync(left.shift());
    return left.length;
  };
  /** When the next may begin: three quarters of the time they take after the last, the longest not counted. */
  const next = () => {
    if (last.filter((p) => p.late).length < 2) return 0;
    const took = last.slice(1).map((p, i) => p.at - last[i].at);
    const all = took.reduce((a, b) => a + b, 0) - Math.max(...took);
    return last.at(-1).at + (0.75 * all) / Math.max(1, took.length - 1);
  };
  return {
    /** A picture begun at `at` is the card's now: whether to wait for it (ready) before the next. */
    drew(at) {
      last.push({ at, late: behind() > 0 });
      if (last.length > 9) last.shift();
      const s = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0);
      if (s) left.push(s);
      gl.flush();
      return left.length > 1 || next() > now();
    },
    /** When it is time for the next. */
    async ready() {
      for (const end = now() + CARD_MS; (behind() > 1 || next() > now()) && now() < end;) await new Promise(wait);
    },
  };
}

/** The `webgl` imports of a core with no WebGL: none of them may be called. */
export function noWebGl() {
  return webglImports({ gl: null }, () => {
    throw new Error('no WebGL here');
  });
}

/**
 * The core's `webgl` imports, on `holder.gl` (openGl's context, or null
 * until the page is given one), reading the core's memory through
 * `memory()` (its buffer now: it may have grown since the last call).
 */
export function webglImports(holder, memory) {
  const objects = new Map();
  let next = 1;
  /** Locations by program and name: WebGL makes a new object for each ask. */
  const locations = new Map();
  const gl = () => {
    if (!holder.gl) throw new Error('no WebGL context for this page');
    return holder.gl;
  };
  const put = (o) => {
    if (!o) return 0;
    const n = next++;
    objects.set(n, o);
    return n;
  };
  const get = (n) => (n === 0 ? null : objects.get(n) ?? null);
  const drop = (n) => {
    const o = get(n);
    objects.delete(n);
    return o;
  };
  const utf8 = new TextDecoder();
  const text = (ptr, len) => utf8.decode(new Uint8Array(memory(), ptr, len));
  // What is asked of the card, for `?fart`: calls that draw and their triangles.
  const drew = { calls: 0, triangles: 0 };
  holder.drew = drew;
  const counted = (corners) => {
    drew.calls += 1;
    drew.triangles += corners / 3;
  };
  /** `s` written into `cap` bytes at `dst`, as much as fits; its whole length. */
  const write = (s, dst, cap) => {
    const b = new TextEncoder().encode(s ?? '');
    new Uint8Array(memory(), dst, Math.min(cap, b.length)).set(b.subarray(0, cap));
    return b.length;
  };
  const floats = (ptr, count) => new Float32Array(memory(), ptr, count);
  /** The array WebGL takes for pixels of `type`: it refuses bytes for floats. */
  const kind = (type) => (type === FLOAT ? Float32Array
    : type === HALF_FLOAT || type === UNSIGNED_SHORT ? Uint16Array
      : type === SHORT ? Int16Array
        : type === INT ? Int32Array
          : type === UNSIGNED_INT ? Uint32Array
            : Uint8Array);
  /** The bytes at `ptr` as `type`'s array: a view where they lie aligned, else a copy. */
  const data = (type, ptr, len) => {
    if (ptr === 0) return null;
    const T = kind(type);
    const n = Math.floor(len / T.BYTES_PER_ELEMENT);
    if (ptr % T.BYTES_PER_ELEMENT === 0) return new T(memory(), ptr, n);
    return new T(new Uint8Array(memory(), ptr, n * T.BYTES_PER_ELEMENT).slice().buffer);
  };
  /**
   * readPixels into the `len` bytes at `ptr`: in place where they lie
   * aligned for `type`, else into a copy whose bytes are then put there;
   * nothing for no bytes (`ptr` 0).
   */
  const readInto = (x, y, w, h, format, type, ptr, len) => {
    if (ptr === 0) return;
    const T = kind(type);
    const n = Math.floor(len / T.BYTES_PER_ELEMENT);
    if (ptr % T.BYTES_PER_ELEMENT === 0) {
      gl().readPixels(x, y, w, h, format, type, new T(memory(), ptr, n));
      return;
    }
    const into = new T(n);
    gl().readPixels(x, y, w, h, format, type, into);
    new Uint8Array(memory(), ptr, n * T.BYTES_PER_ELEMENT).set(new Uint8Array(into.buffer));
  };
  const location = (n) => get(n);

  return {
    active_texture: (unit) => gl().activeTexture(unit),
    attach_shader: (p, s) => gl().attachShader(get(p), get(s)),
    bind_attrib_location: (p, i, ptr, len) => gl().bindAttribLocation(get(p), i, text(ptr, len)),
    bind_buffer: (t, b) => gl().bindBuffer(t, get(b)),
    bind_framebuffer: (t, f) => gl().bindFramebuffer(t, get(f)),
    bind_renderbuffer: (t, r) => gl().bindRenderbuffer(t, get(r)),
    bind_texture: (t, x) => gl().bindTexture(t, get(x)),
    bind_vertex_array: (v) => gl().bindVertexArray(get(v)),
    blend_func: (s, d) => gl().blendFunc(s, d),
    blit_framebuffer: (a, b, c, d, e, f, g, h, mask, filter) => gl().blitFramebuffer(a, b, c, d, e, f, g, h, mask, filter),
    buffer_data: (t, ptr, len, usage) => gl().bufferData(t, new Uint8Array(memory(), ptr, len), usage),
    check_framebuffer_status: (t) => gl().checkFramebufferStatus(t),
    clear: (mask) => gl().clear(mask),
    clear_color: (r, g, b, a) => gl().clearColor(r, g, b, a),
    clear_depth: (d) => gl().clearDepth(d),
    compile_shader: (s) => gl().compileShader(get(s)),
    create_buffer: () => put(gl().createBuffer()),
    create_framebuffer: () => put(gl().createFramebuffer()),
    create_program: () => put(gl().createProgram()),
    create_renderbuffer: () => put(gl().createRenderbuffer()),
    create_shader: (kind) => put(gl().createShader(kind)),
    create_texture: () => put(gl().createTexture()),
    create_vertex_array: () => put(gl().createVertexArray()),
    delete_buffer: (n) => gl().deleteBuffer(drop(n)),
    delete_framebuffer: (n) => gl().deleteFramebuffer(drop(n)),
    delete_renderbuffer: (n) => gl().deleteRenderbuffer(drop(n)),
    delete_shader: (n) => gl().deleteShader(drop(n)),
    delete_texture: (n) => gl().deleteTexture(drop(n)),
    delete_vertex_array: (n) => gl().deleteVertexArray(drop(n)),
    depth_func: (f) => gl().depthFunc(f),
    depth_mask: (on) => gl().depthMask(on !== 0),
    detach_shader: (p, s) => gl().detachShader(get(p), get(s)),
    disable: (cap) => gl().disable(cap),
    disable_vertex_attrib_array: (i) => gl().disableVertexAttribArray(i),
    draw_arrays: (mode, first, count) => {
      counted(count);
      gl().drawArrays(mode, first, count);
    },
    draw_arrays_instanced: (mode, first, count, n) => {
      counted(count * n);
      gl().drawArraysInstanced(mode, first, count, n);
    },
    draw_buffers: (ptr, count) => gl().drawBuffers([...new Uint32Array(memory(), ptr, count)]),
    draw_elements: (mode, count, type, offset) => {
      counted(count);
      gl().drawElements(mode, count, type, offset);
    },
    draw_elements_instanced: (mode, count, type, offset, n) => {
      counted(count * n);
      gl().drawElementsInstanced(mode, count, type, offset, n);
    },
    enable: (cap) => gl().enable(cap),
    enable_vertex_attrib_array: (i) => gl().enableVertexAttribArray(i),
    framebuffer_renderbuffer: (t, a, rt, r) => gl().framebufferRenderbuffer(t, a, rt, get(r)),
    framebuffer_texture_2d: (t, a, tt, x, level) => gl().framebufferTexture2D(t, a, tt, get(x), level),
    get_error: () => gl().getError(),
    is_context_lost: () => Number(gl().isContextLost()),
    get_parameter_i32: (p) => gl().getParameter(p) | 0,
    get_parameter_string: (p, dst, cap) => write(String(gl().getParameter(p)), dst, cap),
    get_program_info_log: (p, dst, cap) => write(gl().getProgramInfoLog(get(p)), dst, cap),
    get_program_link_status: (p) => (gl().getProgramParameter(get(p), gl().LINK_STATUS) ? 1 : 0),
    get_shader_compile_status: (s) => (gl().getShaderParameter(get(s), gl().COMPILE_STATUS) ? 1 : 0),
    get_shader_info_log: (s, dst, cap) => write(gl().getShaderInfoLog(get(s)), dst, cap),
    get_uniform_location: (p, ptr, len) => {
      const name = text(ptr, len);
      const key = `${p}\n${name}`;
      if (!locations.has(key)) locations.set(key, put(gl().getUniformLocation(get(p), name)));
      return locations.get(key);
    },
    link_program: (p) => gl().linkProgram(get(p)),
    pixel_store_i32: (p, v) => gl().pixelStorei(p, v),
    read_buffer: (src) => gl().readBuffer(src),
    read_pixels: readInto,
    renderbuffer_storage: (t, f, w, h) => gl().renderbufferStorage(t, f, w, h),
    renderbuffer_storage_multisample: (t, s, f, w, h) => gl().renderbufferStorageMultisample(t, s, f, w, h),
    scissor: (x, y, w, h) => gl().scissor(x, y, w, h),
    shader_source: (s, ptr, len) => gl().shaderSource(get(s), text(ptr, len)),
    tex_image_2d: (t, level, internal, w, h, border, format, type, ptr, len) =>
      gl().texImage2D(t, level, internal, w, h, border, format, type, data(type, ptr, len)),
    tex_parameter_i32: (t, p, v) => gl().texParameteri(t, p, v),
    tex_sub_image_2d: (t, level, x, y, w, h, format, type, ptr, len) =>
      gl().texSubImage2D(t, level, x, y, w, h, format, type, data(type, ptr, len)),
    uniform_1_f32: (l, x) => gl().uniform1f(location(l), x),
    uniform_1_f32_slice: (l, ptr, n) => gl().uniform1fv(location(l), floats(ptr, n)),
    uniform_1_i32: (l, x) => gl().uniform1i(location(l), x),
    uniform_2_f32: (l, x, y) => gl().uniform2f(location(l), x, y),
    uniform_2_i32: (l, x, y) => gl().uniform2i(location(l), x, y),
    uniform_3_f32: (l, x, y, z) => gl().uniform3f(location(l), x, y, z),
    uniform_3_f32_slice: (l, ptr, n) => gl().uniform3fv(location(l), floats(ptr, n)),
    uniform_4_f32: (l, x, y, z, w) => gl().uniform4f(location(l), x, y, z, w),
    uniform_matrix_3_f32_slice: (l, tr, ptr, n) => gl().uniformMatrix3fv(location(l), tr !== 0, floats(ptr, n)),
    uniform_matrix_4_f32_slice: (l, tr, ptr, n) => gl().uniformMatrix4fv(location(l), tr !== 0, floats(ptr, n)),
    use_program: (p) => gl().useProgram(get(p)),
    vertex_attrib_divisor: (i, d) => gl().vertexAttribDivisor(i, d),
    vertex_attrib_pointer_f32: (i, size, type, norm, stride, offset) =>
      gl().vertexAttribPointer(i, size, type, norm !== 0, stride, offset),
    vertex_attrib_pointer_i32: (i, size, type, stride, offset) => gl().vertexAttribIPointer(i, size, type, stride, offset),
    viewport: (x, y, w, h) => gl().viewport(x, y, w, h),
  };
}
