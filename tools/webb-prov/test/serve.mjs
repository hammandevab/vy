// The web view for a person: http://127.0.0.1:8080/?page=hello (or text,
// dashboard), after tools/webb-prov/build.sh.
//
//   node tools/webb-prov/test/serve.mjs [port]

import { serve, needBuilt } from './common.mjs';

needBuilt([]);
const server = await serve(Number(process.argv[2] ?? 8080));
console.log(`http://127.0.0.1:${server.address().port}/?page=hello`);
