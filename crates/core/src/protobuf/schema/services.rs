use super::builder::{qualified, SchemaBuilder, SEPARATOR};
use super::FieldType;
use crate::protobuf::method::ProtoMethod;
use crate::protobuf::syntax::{MessageReference, ServiceDeclaration};

const METHOD_SEPARATOR: char = '/';

impl SchemaBuilder {
    pub(super) fn link_services(&mut self, package: &str, services: Vec<ServiceDeclaration>) {
        for service in services {
            let name = qualified(package, &service.name);
            for method in service.methods {
                let linked = ProtoMethod {
                    path: format!("{name}{METHOD_SEPARATOR}{}", method.name),
                    input: self.message_name(&method.input, package),
                    output: self.message_name(&method.output, package),
                    client_streaming: method.input.streamed,
                    server_streaming: method.output.streamed,
                };
                self.schema.methods.push(linked);
            }
        }
    }

    fn message_name(&self, reference: &MessageReference, package: &str) -> String {
        match self.find(&reference.name, package) {
            Some(FieldType::Message(index)) => self.schema.messages[index].name.clone(),
            _ => reference.name.trim_start_matches(SEPARATOR).to_string(),
        }
    }
}
