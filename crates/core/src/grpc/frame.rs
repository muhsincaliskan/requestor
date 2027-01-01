use super::GrpcReplyError;

const UNCOMPRESSED: u8 = 0;
const LENGTH_BYTES: usize = 4;
const HEAD_BYTES: usize = 1 + LENGTH_BYTES;

pub(crate) fn frame(message: &[u8]) -> Vec<u8> {
    let mut framed = Vec::with_capacity(HEAD_BYTES + message.len());
    framed.push(UNCOMPRESSED);
    framed.extend((message.len() as u32).to_be_bytes());
    framed.extend_from_slice(message);
    framed
}

pub(super) struct Frames<'b> {
    rest: &'b [u8],
}

impl<'b> Frames<'b> {
    pub(super) fn of(body: &'b [u8]) -> Self {
        Frames { rest: body }
    }

    pub(super) fn unread(&self) -> usize {
        self.rest.len()
    }

    fn split_first(&self) -> Option<(u8, &'b [u8], &'b [u8])> {
        let (flag, rest) = self.rest.split_first()?;
        let (length, rest) = rest.split_first_chunk::<LENGTH_BYTES>()?;
        let length = usize::try_from(u32::from_be_bytes(*length)).ok()?;
        let (message, rest) = rest.split_at_checked(length)?;
        Some((*flag, message, rest))
    }
}

impl<'b> Iterator for Frames<'b> {
    type Item = Result<&'b [u8], GrpcReplyError>;

    fn next(&mut self) -> Option<Self::Item> {
        let (flag, message, rest) = self.split_first()?;
        self.rest = rest;
        Some(match flag {
            UNCOMPRESSED => Ok(message),
            _ => Err(GrpcReplyError::Compressed),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{frame, Frames};
    use crate::grpc::GrpcReplyError;

    #[test]
    fn framed_messages_are_read_back_in_order() {
        let body = [frame(b"one"), frame(b""), frame(b"three")].concat();
        let messages: Result<Vec<_>, _> = Frames::of(&body).collect();
        assert_eq!(messages.unwrap(), [&b"one"[..], b"", b"three"]);
    }

    #[test]
    fn a_cut_off_message_is_left_out() {
        let body = [frame(b"one"), frame(b"two")].concat();
        for length in frame(b"one").len()..body.len() {
            assert_eq!(Frames::of(&body[..length]).count(), 1, "{length}");
        }
    }

    #[test]
    fn compressed_messages_are_refused() {
        let mut body = frame(b"one");
        body[0] = 1;
        let first = Frames::of(&body).next();
        assert_eq!(first, Some(Err(GrpcReplyError::Compressed)));
    }
}
