//! Программный аутентификатор для тестов passkey: делает то, что браузер и ключ пользователя (ES256, подтверждение пользователя есть).

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ciborium::value::Value as Cbor;
use p256::ecdsa::{Signature, SigningKey, signature::Signer};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const UP_UV: u8 = 0x05;
const AT: u8 = 0x40;

pub struct Authenticator {
    key: SigningKey,
    pub credential_id: Vec<u8>,
    counter: u32,
    /// Присылает ли ключ счётчик (аппаратные токены) или всегда нуль (синхронизируемые passkey).
    counts: bool,
}

fn b64(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

impl Authenticator {
    pub fn new(seed: u8) -> Self {
        Self {
            key: SigningKey::from_bytes((&[seed; 32]).into()).unwrap(),
            credential_id: vec![seed; 16],
            counter: 0,
            counts: true,
        }
    }

    pub fn without_counter(mut self) -> Self {
        self.counts = false;
        self
    }

    fn cose(&self) -> Vec<u8> {
        let point = self.key.verifying_key().to_sec1_point(false);
        let map = Cbor::Map(vec![
            (Cbor::Integer(1.into()), Cbor::Integer(2.into())),
            (Cbor::Integer(3.into()), Cbor::Integer((-7).into())),
            (Cbor::Integer((-1).into()), Cbor::Integer(1.into())),
            (
                Cbor::Integer((-2).into()),
                Cbor::Bytes(point.x().unwrap().to_vec()),
            ),
            (
                Cbor::Integer((-3).into()),
                Cbor::Bytes(point.y().unwrap().to_vec()),
            ),
        ]);
        let mut out = Vec::new();
        ciborium::into_writer(&map, &mut out).unwrap();
        out
    }

    fn client_data(kind: &str, challenge: &str, origin: &str) -> Vec<u8> {
        json!({ "type": kind, "challenge": challenge, "origin": origin, "crossOrigin": false })
            .to_string()
            .into_bytes()
    }

    fn auth_data(rp_id: &str, flags: u8, counter: u32) -> Vec<u8> {
        let mut data = Sha256::digest(rp_id.as_bytes()).to_vec();
        data.push(flags);
        data.extend_from_slice(&counter.to_be_bytes());
        data
    }

    /// Ответ `navigator.credentials.create` на параметры `options` (поле `options` ответа API) со страницы `origin`.
    pub fn register(&self, options: &Value, origin: &str) -> Value {
        let challenge = options["challenge"].as_str().unwrap();
        let rp_id = options["rp"]["id"].as_str().unwrap();
        let client_data = Self::client_data("webauthn.create", challenge, origin);
        let mut auth = Self::auth_data(rp_id, UP_UV | AT, 0);
        auth.extend_from_slice(&[0u8; 16]);
        auth.extend_from_slice(&(self.credential_id.len() as u16).to_be_bytes());
        auth.extend_from_slice(&self.credential_id);
        auth.extend_from_slice(&self.cose());
        let attestation = Cbor::Map(vec![
            (Cbor::Text("fmt".into()), Cbor::Text("none".into())),
            (Cbor::Text("attStmt".into()), Cbor::Map(vec![])),
            (Cbor::Text("authData".into()), Cbor::Bytes(auth)),
        ]);
        let mut object = Vec::new();
        ciborium::into_writer(&attestation, &mut object).unwrap();
        json!({
            "id": b64(&self.credential_id),
            "client_data_json": b64(&client_data),
            "attestation_object": b64(&object),
        })
    }

    /// Ответ `navigator.credentials.get`; счётчик растёт на единицу, если ключ его ведёт.
    pub fn assert(&mut self, options: &Value, origin: &str) -> Value {
        self.assert_with(options, origin, "webauthn.get", UP_UV)
    }

    /// То же, но с подменой типа операции и флагов (для проверки отказов).
    pub fn assert_with(&mut self, options: &Value, origin: &str, kind: &str, flags: u8) -> Value {
        let challenge = options["challenge"].as_str().unwrap();
        let rp_id = options["rpId"].as_str().unwrap();
        if self.counts {
            self.counter += 1;
        }
        let client_data = Self::client_data(kind, challenge, origin);
        let auth = Self::auth_data(rp_id, flags, self.counter);
        let mut signed = auth.clone();
        signed.extend_from_slice(&Sha256::digest(&client_data));
        let signature: Signature = self.key.sign(&signed);
        json!({
            "id": b64(&self.credential_id),
            "client_data_json": b64(&client_data),
            "authenticator_data": b64(&auth),
            "signature": b64(signature.to_der().as_bytes()),
        })
    }
}
