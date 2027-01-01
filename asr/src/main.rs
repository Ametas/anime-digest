//! Внутренний сервис распознавания. Модель готова до открытия сокета.
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::sync::Arc;
use std::time::Duration;

use tinyasr::{Files, Models, Transcription};

mod http;

const PORT: u16 = 8080;

fn check() -> std::io::Result<()> {
    let timeout = Duration::from_secs(2);
    let mut socket = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, PORT).into(), timeout)?;
    socket.set_read_timeout(Some(timeout))?;
    socket.set_write_timeout(Some(timeout))?;
    socket.write_all(b"GET /ready HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")?;
    let mut prefix = [0; 12];
    socket.read_exact(&mut prefix)?;
    if &prefix != b"HTTP/1.1 200" {
        return Err(std::io::Error::other("ASR is not ready"));
    }
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::args().nth(1).as_deref() == Some("--healthcheck") {
        return Ok(check()?);
    }
    let mut model = Models::load(Files {
        asr: &std::fs::read("asr.tzf")?,
        vad: &std::fs::read("vad.onnx")?,
    })?;
    if !http::LANGUAGES.iter().all(|l| model.langs().contains(l)) {
        return Err("wrong ASR language pack".into());
    }
    model.set_threads(2);
    let app = http::router(Arc::new(move |lang, bytes| {
        let audio: Vec<f32> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| f32::from(i16::from_le_bytes(*pair)) / 32768.0)
            .collect();
        let mut text = String::new();
        for word in Transcription::new(&model, &audio, &[lang], 4).flatten() {
            if !word.join && !text.is_empty() {
                text.push(' ');
            }
            text.push_str(&word.text);
        }
        text
    }));
    let listener = tokio::net::TcpListener::bind((Ipv4Addr::UNSPECIFIED, PORT)).await?;
    axum::serve(listener, app).await?;
    Ok(())
}
