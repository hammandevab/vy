//! The reviews' tests of the client's shell. They try the shell from the
//! outside, through its model without a window, and are a crate of their own
//! only because no crate may be larger than SPEC-12.3.1 says.

#[cfg(test)]
mod review_0069;
#[cfg(test)]
mod review_0070;
#[cfg(test)]
mod review_0071;
#[cfg(test)]
mod review_0073;
