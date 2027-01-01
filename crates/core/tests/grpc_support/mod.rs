use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread::{self, JoinHandle};
use std::time::Duration;

const PREFACE_BYTES: usize = 24;
const FRAME_HEAD_BYTES: usize = 9;
const DATA: u8 = 0;
const HEADERS: u8 = 1;
const SETTINGS: u8 = 4;
const END_STREAM: u8 = 1;
const END_HEADERS: u8 = 4;
const STREAM: u32 = 1;
const STATUS_200: u8 = 0x88;

pub type Fields<'a> = &'a [(&'a str, &'a str)];

pub struct Script {
    pub headers: Vec<(&'static str, &'static str)>,
    pub data: Vec<Vec<u8>>,
    pub trailers: Option<Vec<(&'static str, &'static str)>>,
    pub stays_open: bool,
}

pub struct GrpcServer {
    pub address: String,
    received: JoinHandle<Vec<u8>>,
}

impl GrpcServer {
    pub fn answering(script: Script) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let received = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let body = read_request(&mut stream);
            script.play(&mut stream);
            body
        });
        GrpcServer { address, received }
    }

    pub fn received(self) -> Vec<u8> {
        self.received.join().unwrap()
    }
}

impl Script {
    fn play(&self, stream: &mut TcpStream) {
        let only = self.trailers.is_none() && self.data.is_empty() && !self.stays_open;
        let mut head = vec![STATUS_200];
        head.extend(header_block(&self.headers));
        write_frame(stream, HEADERS, flags(only), STREAM, &head);
        for data in &self.data {
            write_frame(stream, DATA, 0, STREAM, data);
        }
        if let Some(trailers) = &self.trailers {
            write_frame(
                stream,
                HEADERS,
                flags(true),
                STREAM,
                &header_block(trailers),
            );
        }
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let _ = stream.read_to_end(&mut Vec::new());
    }
}

fn flags(ends: bool) -> u8 {
    END_HEADERS | if ends { END_STREAM } else { 0 }
}

fn header_block(fields: Fields) -> Vec<u8> {
    let mut block = Vec::new();
    for (name, value) in fields {
        block.push(0);
        for text in [name, value] {
            block.push(u8::try_from(text.len()).unwrap());
            block.extend(text.bytes());
        }
    }
    block
}

fn read_request(stream: &mut TcpStream) -> Vec<u8> {
    stream.read_exact(&mut [0; PREFACE_BYTES]).unwrap();
    write_frame(stream, SETTINGS, 0, 0, &[]);
    let mut body = Vec::new();
    loop {
        let mut head = [0; FRAME_HEAD_BYTES];
        stream.read_exact(&mut head).unwrap();
        let length = u32::from_be_bytes([0, head[0], head[1], head[2]]);
        let mut payload = vec![0; length as usize];
        stream.read_exact(&mut payload).unwrap();
        let (kind, flags) = (head[3], head[4]);
        if kind == DATA {
            body.extend(payload);
        }
        if matches!(kind, DATA | HEADERS) && flags & END_STREAM != 0 {
            return body;
        }
    }
}

fn write_frame(stream: &mut TcpStream, kind: u8, flags: u8, id: u32, payload: &[u8]) {
    let length = u32::try_from(payload.len()).unwrap().to_be_bytes();
    let mut frame = vec![length[1], length[2], length[3], kind, flags];
    frame.extend(id.to_be_bytes());
    frame.extend_from_slice(payload);
    stream.write_all(&frame).unwrap();
}
