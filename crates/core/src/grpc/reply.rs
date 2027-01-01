use super::call::GrpcCall;
use super::frame::Frames;
use super::messages::MessageList;
use super::GrpcReplyError;

pub(crate) struct ReplyReader<'c> {
    call: &'c GrpcCall,
    pending: Vec<u8>,
    single: Option<String>,
    list: MessageList,
}

impl<'c> ReplyReader<'c> {
    pub(crate) fn of(call: &'c GrpcCall) -> Self {
        ReplyReader {
            call,
            pending: Vec::new(),
            single: None,
            list: MessageList::default(),
        }
    }

    pub(crate) fn accept(
        &mut self,
        data: &[u8],
        on_message: &mut dyn FnMut(&str),
    ) -> Result<(), GrpcReplyError> {
        self.pending.extend_from_slice(data);
        let mut frames = Frames::of(&self.pending);
        for message in frames.by_ref() {
            let text = self.call.read_message(message?)?;
            if self.call.streams_replies() {
                self.list.push(&text);
                on_message(&text);
            } else {
                self.single.get_or_insert(text);
            }
        }
        let read = self.pending.len() - frames.unread();
        self.pending.drain(..read);
        Ok(())
    }

    pub(crate) fn has_messages(&self) -> bool {
        self.single.is_some() || !self.list.is_empty()
    }

    pub(crate) fn into_body(self) -> Vec<u8> {
        match self.single {
            Some(text) => text.into_bytes(),
            None => self.list.into_json(),
        }
    }
}
