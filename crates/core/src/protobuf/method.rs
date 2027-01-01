use super::error::EncodeError;
use super::schema::ProtoSchema;
use crate::json_tree::JsonNode;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtoMethod {
    pub path: String,
    pub input: String,
    pub output: String,
    pub client_streaming: bool,
    pub server_streaming: bool,
}

impl ProtoSchema {
    pub fn method(&self, path: &str) -> Option<&ProtoMethod> {
        self.methods().iter().find(|method| method.path == path)
    }

    pub fn encode_input(
        &self,
        method: &ProtoMethod,
        json: JsonNode,
    ) -> Result<Vec<Vec<u8>>, EncodeError> {
        match json {
            JsonNode::Array(messages) if method.client_streaming => messages
                .into_iter()
                .enumerate()
                .map(|(position, message)| {
                    self.encode(&method.input, message)
                        .map_err(|error| error.inside_item(position))
                })
                .collect(),
            single => Ok(vec![self.encode(&method.input, single)?]),
        }
    }

    pub fn sample_input(&self, method: &ProtoMethod) -> Option<JsonNode> {
        let sample = self.sample(&method.input)?;
        Some(match method.client_streaming {
            true => JsonNode::Array(vec![sample]),
            false => sample,
        })
    }
}
