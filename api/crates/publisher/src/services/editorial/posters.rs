//! Постеры для обложки рубрики (откуда их можно брать, решает `services::images`).
//! Недоступный постер не мешает выпуску: обложка рисуется из остальных или только с маскотом.
use std::time::Duration;

use crate::services::images;

/// Больше на обложку не помещается (`digestcover.PosterCount`).
const COUNT: usize = 5;

/// Кадры для стандартного ввода `digest-cover`: длина (4 байта, big-endian) и картинка, в порядке тайтлов.
pub(super) async fn frames<'a>(sources: impl Iterator<Item = Option<&'a str>>) -> Vec<u8> {
    let Ok(client) = images::client(Duration::from_secs(6)) else {
        return Vec::new();
    };
    let tasks: Vec<_> = sources
        .flatten()
        .take(COUNT)
        .map(|src| tokio::spawn(images::fetch(client.clone(), src.to_owned())))
        .collect();
    let mut out = Vec::new();
    for task in tasks {
        let Ok(Some(image)) = task.await else {
            continue;
        };
        out.extend(framed(&image));
    }
    out
}

/// Одна картинка в том же виде: длина и содержимое.
pub(super) fn framed(image: &[u8]) -> Vec<u8> {
    [&(image.len() as u32).to_be_bytes(), image].concat()
}
