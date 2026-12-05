//! Проверка WebAuthn на чистом Rust (без OpenSSL): регистрация с `attestation: "none"` и вход по подписи ES256 (P-256).
//!
//! Сервер просит у браузера один алгоритм (ES256, COSE `-7`), его умеют все платформенные ключи и аппаратные токены, поэтому
//! разбирать RS256 и EdDSA не нужно. Аттестацию не проверяем (доверие к модели ключа тут ни к чему: ключ заводит уже вошедший
//! администратор), но всё остальное из спецификации (W3C WebAuthn L2, §7.1 и §7.2) проверяется:
//!
//! * `clientDataJSON`: тип операции, вызов (challenge) и происхождение (origin) совпадают с ожидаемыми, `crossOrigin` не поднят;
//! * `authenticatorData`: хеш RP ID, флаги UP (человек присутствовал) и UV (человек подтверждён биометрией или PIN);
//! * подпись над `authenticatorData || SHA-256(clientDataJSON)` проверяется сохранённым публичным ключом;
//! * счётчик подписей не откатывается (клон ключа). Ключи, которые всегда присылают 0 (синхронизируемые passkey), допустимы.

use ciborium::value::Value;
use p256::ecdsa::{Signature, VerifyingKey, signature::Verifier};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

/// Что сервер ждёт от этой операции.
pub struct Expect<'a> {
    /// Вызов в base64url, выданный сервером для этой операции.
    pub challenge: &'a str,
    /// Происхождение страницы целиком (`https://site.example`).
    pub origin: &'a str,
    /// RP ID: домен без порта и схемы.
    pub rp_id: &'a str,
}

/// Почему операция отклонена. Наружу идёт только общий отказ, детали — в журнал.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reject {
    ClientData,
    Challenge,
    Origin,
    RpId,
    Flags,
    Attestation,
    PublicKey,
    Signature,
    Counter,
}

/// Новый ключ, разобранный из ответа `navigator.credentials.create`.
#[derive(Debug, PartialEq, Eq)]
pub struct NewCredential {
    pub credential_id: Vec<u8>,
    /// SEC1, несжатая точка: `0x04 || X || Y`, 65 байт.
    pub public_key: Vec<u8>,
    pub sign_count: u32,
}

const FLAG_UP: u8 = 0x01;
const FLAG_UV: u8 = 0x04;
const FLAG_AT: u8 = 0x40;
const COSE_EC2: i128 = 2;
const COSE_ES256: i128 = -7;
const COSE_P256: i128 = 1;

#[derive(Deserialize)]
struct ClientData {
    #[serde(rename = "type")]
    kind: String,
    challenge: String,
    origin: String,
    #[serde(rename = "crossOrigin", default)]
    cross_origin: bool,
}

fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && bool::from(a.as_bytes().ct_eq(b.as_bytes()))
}

fn check_client_data(json: &[u8], kind: &str, expect: &Expect) -> Result<(), Reject> {
    let data: ClientData = serde_json::from_slice(json).map_err(|_| Reject::ClientData)?;
    if data.kind != kind || data.cross_origin {
        return Err(Reject::ClientData);
    }
    if !same(&data.challenge, expect.challenge) {
        return Err(Reject::Challenge);
    }
    if data.origin != expect.origin {
        return Err(Reject::Origin);
    }
    Ok(())
}

struct AuthData<'a> {
    rp_id_hash: &'a [u8],
    flags: u8,
    sign_count: u32,
    rest: &'a [u8],
}

fn parse_auth_data(data: &[u8]) -> Option<AuthData<'_>> {
    if data.len() < 37 {
        return None;
    }
    Some(AuthData {
        rp_id_hash: &data[..32],
        flags: data[32],
        sign_count: u32::from_be_bytes(data[33..37].try_into().ok()?),
        rest: &data[37..],
    })
}

fn check_auth_data(auth: &AuthData, expect: &Expect) -> Result<(), Reject> {
    let want = Sha256::digest(expect.rp_id.as_bytes());
    if !bool::from(auth.rp_id_hash.ct_eq(want.as_slice())) {
        return Err(Reject::RpId);
    }
    if auth.flags & FLAG_UP == 0 || auth.flags & FLAG_UV == 0 {
        return Err(Reject::Flags);
    }
    Ok(())
}

fn cose_int(map: &[(Value, Value)], key: i128) -> Option<i128> {
    map.iter().find_map(|(k, v)| match (k, v) {
        (Value::Integer(k), Value::Integer(v)) if i128::from(*k) == key => Some(i128::from(*v)),
        _ => None,
    })
}

fn cose_bytes(map: &[(Value, Value)], key: i128) -> Option<&Vec<u8>> {
    map.iter().find_map(|(k, v)| match (k, v) {
        (Value::Integer(k), Value::Bytes(b)) if i128::from(*k) == key => Some(b),
        _ => None,
    })
}

/// Ключ из COSE_Key (RFC 9053): только EC2 / P-256 / ES256. Возвращает SEC1 (65 байт), проверив, что точка лежит на кривой.
fn public_key_from_cose(cose: &[u8]) -> Result<Vec<u8>, Reject> {
    let Value::Map(map) = ciborium::from_reader::<Value, _>(cose).map_err(|_| Reject::PublicKey)?
    else {
        return Err(Reject::PublicKey);
    };
    if cose_int(&map, 1) != Some(COSE_EC2)
        || cose_int(&map, 3) != Some(COSE_ES256)
        || cose_int(&map, -1) != Some(COSE_P256)
    {
        return Err(Reject::PublicKey);
    }
    let (Some(x), Some(y)) = (cose_bytes(&map, -2), cose_bytes(&map, -3)) else {
        return Err(Reject::PublicKey);
    };
    if x.len() != 32 || y.len() != 32 {
        return Err(Reject::PublicKey);
    }
    let mut sec1 = Vec::with_capacity(65);
    sec1.push(0x04);
    sec1.extend_from_slice(x);
    sec1.extend_from_slice(y);
    VerifyingKey::from_sec1_bytes(&sec1).map_err(|_| Reject::PublicKey)?;
    Ok(sec1)
}

/// Регистрация: `clientDataJSON` и `attestationObject` из ответа браузера.
pub fn verify_registration(
    client_data_json: &[u8],
    attestation_object: &[u8],
    expect: &Expect,
) -> Result<NewCredential, Reject> {
    check_client_data(client_data_json, "webauthn.create", expect)?;

    let Value::Map(object) =
        ciborium::from_reader::<Value, _>(attestation_object).map_err(|_| Reject::Attestation)?
    else {
        return Err(Reject::Attestation);
    };
    let auth_bytes = object
        .iter()
        .find_map(|(k, v)| match (k, v) {
            (Value::Text(k), Value::Bytes(b)) if k == "authData" => Some(b),
            _ => None,
        })
        .ok_or(Reject::Attestation)?;
    let auth = parse_auth_data(auth_bytes).ok_or(Reject::Attestation)?;
    check_auth_data(&auth, expect)?;
    if auth.flags & FLAG_AT == 0 {
        return Err(Reject::Attestation);
    }

    // aaguid (16) | длина id (2) | id | COSE_Key
    let rest = auth.rest;
    if rest.len() < 18 {
        return Err(Reject::Attestation);
    }
    let id_len = usize::from(u16::from_be_bytes([rest[16], rest[17]]));
    if id_len == 0 || id_len > 1023 || rest.len() < 18 + id_len {
        return Err(Reject::Attestation);
    }
    let credential_id = rest[18..18 + id_len].to_vec();
    let public_key = public_key_from_cose(&rest[18 + id_len..])?;
    Ok(NewCredential {
        credential_id,
        public_key,
        sign_count: auth.sign_count,
    })
}

/// Вход: проверяет подпись сохранённым ключом и возвращает новое значение счётчика (его надо сохранить).
pub fn verify_assertion(
    client_data_json: &[u8],
    authenticator_data: &[u8],
    signature_der: &[u8],
    public_key: &[u8],
    stored_count: u32,
    expect: &Expect,
) -> Result<u32, Reject> {
    check_client_data(client_data_json, "webauthn.get", expect)?;
    let auth = parse_auth_data(authenticator_data).ok_or(Reject::Attestation)?;
    check_auth_data(&auth, expect)?;

    let key = VerifyingKey::from_sec1_bytes(public_key).map_err(|_| Reject::PublicKey)?;
    let signature = Signature::from_der(signature_der).map_err(|_| Reject::Signature)?;
    let mut signed = authenticator_data.to_vec();
    signed.extend_from_slice(&Sha256::digest(client_data_json));
    // Подписи с «высоким» S валидны для WebAuthn, а проверка библиотеки принимает только нормализованные: приводим.
    let signature = signature.normalize_s();
    key.verify(&signed, &signature)
        .map_err(|_| Reject::Signature)?;

    // Счётчик должен расти, если им пользуются (хотя бы одна из сторон не нуль): иначе ключ мог быть склонирован.
    if (auth.sign_count != 0 || stored_count != 0) && auth.sign_count <= stored_count {
        return Err(Reject::Counter);
    }
    Ok(auth.sign_count)
}

#[cfg(test)]
mod tests {
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    use p256::ecdsa::{SigningKey, signature::Signer};

    use super::*;

    const ORIGIN: &str = "https://site.example";
    const RP_ID: &str = "site.example";
    const CHALLENGE: &str = "Y2hhbGxlbmdlLWNoYWxsZW5nZS1jaGFsbGVuZ2UtMTI";

    fn expect() -> Expect<'static> {
        Expect {
            challenge: CHALLENGE,
            origin: ORIGIN,
            rp_id: RP_ID,
        }
    }

    /// Ключ «аутентификатора» для тестов: фиксированные байты, случайность не нужна.
    fn authenticator() -> SigningKey {
        SigningKey::from_bytes((&[7u8; 32]).into()).unwrap()
    }

    fn client_data(kind: &str, challenge: &str, origin: &str) -> Vec<u8> {
        serde_json::json!({ "type": kind, "challenge": challenge, "origin": origin, "crossOrigin": false })
            .to_string()
            .into_bytes()
    }

    fn cose(key: &SigningKey) -> Vec<u8> {
        let point = key.verifying_key().to_sec1_point(false);
        let value = Value::Map(vec![
            (Value::Integer(1.into()), Value::Integer(2.into())),
            (Value::Integer(3.into()), Value::Integer((-7).into())),
            (Value::Integer((-1).into()), Value::Integer(1.into())),
            (
                Value::Integer((-2).into()),
                Value::Bytes(point.x().unwrap().to_vec()),
            ),
            (
                Value::Integer((-3).into()),
                Value::Bytes(point.y().unwrap().to_vec()),
            ),
        ]);
        let mut out = Vec::new();
        ciborium::into_writer(&value, &mut out).unwrap();
        out
    }

    fn auth_data(
        rp_id: &str,
        flags: u8,
        count: u32,
        attested: Option<(&[u8], &SigningKey)>,
    ) -> Vec<u8> {
        let mut data = Sha256::digest(rp_id.as_bytes()).to_vec();
        data.push(flags);
        data.extend_from_slice(&count.to_be_bytes());
        if let Some((id, key)) = attested {
            data.extend_from_slice(&[0u8; 16]);
            data.extend_from_slice(&(id.len() as u16).to_be_bytes());
            data.extend_from_slice(id);
            data.extend_from_slice(&cose(key));
        }
        data
    }

    fn attestation(auth: &[u8]) -> Vec<u8> {
        let value = Value::Map(vec![
            (Value::Text("fmt".into()), Value::Text("none".into())),
            (Value::Text("attStmt".into()), Value::Map(vec![])),
            (Value::Text("authData".into()), Value::Bytes(auth.to_vec())),
        ]);
        let mut out = Vec::new();
        ciborium::into_writer(&value, &mut out).unwrap();
        out
    }

    fn register(flags: u8, rp_id: &str) -> Result<NewCredential, Reject> {
        let key = authenticator();
        let auth = auth_data(rp_id, flags, 0, Some((b"cred-id-1", &key)));
        verify_registration(
            &client_data("webauthn.create", CHALLENGE, ORIGIN),
            &attestation(&auth),
            &expect(),
        )
    }

    fn assertion(count: u32, flags: u8, rp_id: &str, cd: &[u8]) -> (Vec<u8>, Vec<u8>) {
        let auth = auth_data(rp_id, flags, count, None);
        let mut signed = auth.clone();
        signed.extend_from_slice(&Sha256::digest(cd));
        let signature: Signature = authenticator().sign(&signed);
        (auth, signature.to_der().as_bytes().to_vec())
    }

    #[test]
    fn a_genuine_registration_yields_the_id_and_a_sec1_key() {
        let new = register(FLAG_UP | FLAG_UV | FLAG_AT, RP_ID).unwrap();
        assert_eq!(new.credential_id, b"cred-id-1");
        assert_eq!(new.public_key.len(), 65);
        assert_eq!(new.public_key[0], 0x04);
        assert_eq!(
            new.public_key,
            authenticator()
                .verifying_key()
                .to_sec1_point(false)
                .as_bytes()
        );
        assert_eq!(new.sign_count, 0);
    }

    #[test]
    fn registration_without_user_verification_presence_or_attested_data_is_refused() {
        assert_eq!(
            register(FLAG_UP | FLAG_AT, RP_ID),
            Err(Reject::Flags),
            "нет UV"
        );
        assert_eq!(
            register(FLAG_UV | FLAG_AT, RP_ID),
            Err(Reject::Flags),
            "нет UP"
        );
        assert_eq!(
            register(FLAG_UP | FLAG_UV, RP_ID),
            Err(Reject::Attestation),
            "нет AT"
        );
        assert_eq!(
            register(FLAG_UP | FLAG_UV | FLAG_AT, "evil.example"),
            Err(Reject::RpId)
        );
    }

    #[test]
    fn registration_checks_type_challenge_origin_and_cross_origin() {
        let key = authenticator();
        let auth = attestation(&auth_data(
            RP_ID,
            FLAG_UP | FLAG_UV | FLAG_AT,
            0,
            Some((b"id", &key)),
        ));
        let cases = [
            (client_data("webauthn.get", CHALLENGE, ORIGIN), Reject::ClientData),
            (client_data("webauthn.create", "другой", ORIGIN), Reject::Challenge),
            (client_data("webauthn.create", CHALLENGE, "https://evil.example"), Reject::Origin),
            (b"not json".to_vec(), Reject::ClientData),
            (
                serde_json::json!({"type":"webauthn.create","challenge":CHALLENGE,"origin":ORIGIN,"crossOrigin":true})
                    .to_string()
                    .into_bytes(),
                Reject::ClientData,
            ),
        ];
        for (cd, want) in cases {
            assert_eq!(verify_registration(&cd, &auth, &expect()), Err(want));
        }
        assert_eq!(
            verify_registration(
                &client_data("webauthn.create", CHALLENGE, ORIGIN),
                b"garbage",
                &expect()
            ),
            Err(Reject::Attestation)
        );
    }

    #[test]
    fn a_key_with_another_algorithm_or_a_point_off_the_curve_is_refused() {
        let key = authenticator();
        let mut bad_alg = auth_data(RP_ID, FLAG_UP | FLAG_UV | FLAG_AT, 0, Some((b"id", &key)));
        // подменяем alg -7 (0x26) на -257 (RS256: 0x39 0x01 0x00) не пересобирая карту: проще собрать ключ заново
        let value = Value::Map(vec![
            (Value::Integer(1.into()), Value::Integer(3.into())),
            (Value::Integer(3.into()), Value::Integer((-257).into())),
        ]);
        let mut cose_rsa = Vec::new();
        ciborium::into_writer(&value, &mut cose_rsa).unwrap();
        bad_alg.truncate(37 + 16 + 2 + 2);
        bad_alg.extend_from_slice(&cose_rsa);
        assert_eq!(
            verify_registration(
                &client_data("webauthn.create", CHALLENGE, ORIGIN),
                &attestation(&bad_alg),
                &expect()
            ),
            Err(Reject::PublicKey)
        );
        // точка не на кривой: X и Y из единиц
        let value = Value::Map(vec![
            (Value::Integer(1.into()), Value::Integer(2.into())),
            (Value::Integer(3.into()), Value::Integer((-7).into())),
            (Value::Integer((-1).into()), Value::Integer(1.into())),
            (Value::Integer((-2).into()), Value::Bytes(vec![1; 32])),
            (Value::Integer((-3).into()), Value::Bytes(vec![1; 32])),
        ]);
        let mut cose_off = Vec::new();
        ciborium::into_writer(&value, &mut cose_off).unwrap();
        let mut off = auth_data(RP_ID, FLAG_UP | FLAG_UV | FLAG_AT, 0, Some((b"id", &key)));
        off.truncate(37 + 16 + 2 + 2);
        off.extend_from_slice(&cose_off);
        assert_eq!(
            verify_registration(
                &client_data("webauthn.create", CHALLENGE, ORIGIN),
                &attestation(&off),
                &expect()
            ),
            Err(Reject::PublicKey)
        );
    }

    #[test]
    fn a_genuine_assertion_passes_and_returns_the_new_counter() {
        let key = authenticator().verifying_key().to_sec1_point(false);
        let cd = client_data("webauthn.get", CHALLENGE, ORIGIN);
        let (auth, sig) = assertion(5, FLAG_UP | FLAG_UV, RP_ID, &cd);
        assert_eq!(
            verify_assertion(&cd, &auth, &sig, key.as_bytes(), 4, &expect()),
            Ok(5)
        );
        // ключи, которые всегда присылают 0, допустимы
        let (auth0, sig0) = assertion(0, FLAG_UP | FLAG_UV, RP_ID, &cd);
        assert_eq!(
            verify_assertion(&cd, &auth0, &sig0, key.as_bytes(), 0, &expect()),
            Ok(0)
        );
    }

    #[test]
    fn an_assertion_is_refused_for_a_wrong_signature_key_context_flags_or_rolled_back_counter() {
        let key = authenticator().verifying_key().to_sec1_point(false);
        let other = SigningKey::from_bytes((&[9u8; 32]).into())
            .unwrap()
            .verifying_key()
            .to_sec1_point(false);
        let cd = client_data("webauthn.get", CHALLENGE, ORIGIN);
        let (auth, sig) = assertion(5, FLAG_UP | FLAG_UV, RP_ID, &cd);

        // чужой ключ
        assert_eq!(
            verify_assertion(&cd, &auth, &sig, other.as_bytes(), 0, &expect()),
            Err(Reject::Signature)
        );
        // подпись над другими данными клиента
        let cd2 = client_data("webauthn.get", CHALLENGE, "https://evil.example");
        assert_eq!(
            verify_assertion(&cd2, &auth, &sig, key.as_bytes(), 0, &expect()),
            Err(Reject::Origin)
        );
        // испорченная подпись и мусор вместо DER
        let mut broken = sig.clone();
        *broken.last_mut().unwrap() ^= 1;
        assert_eq!(
            verify_assertion(&cd, &auth, &broken, key.as_bytes(), 0, &expect()),
            Err(Reject::Signature)
        );
        assert_eq!(
            verify_assertion(&cd, &auth, b"junk", key.as_bytes(), 0, &expect()),
            Err(Reject::Signature)
        );
        // регистрационный тип вместо входа
        let create = client_data("webauthn.create", CHALLENGE, ORIGIN);
        assert_eq!(
            verify_assertion(&create, &auth, &sig, key.as_bytes(), 0, &expect()),
            Err(Reject::ClientData)
        );
        // без UV и чужой RP ID
        let (no_uv, sig_no_uv) = assertion(5, FLAG_UP, RP_ID, &cd);
        assert_eq!(
            verify_assertion(&cd, &no_uv, &sig_no_uv, key.as_bytes(), 0, &expect()),
            Err(Reject::Flags)
        );
        let (alien, sig_alien) = assertion(5, FLAG_UP | FLAG_UV, "evil.example", &cd);
        assert_eq!(
            verify_assertion(&cd, &alien, &sig_alien, key.as_bytes(), 0, &expect()),
            Err(Reject::RpId)
        );
        // счётчик не растёт: клон
        assert_eq!(
            verify_assertion(&cd, &auth, &sig, key.as_bytes(), 5, &expect()),
            Err(Reject::Counter)
        );
        assert_eq!(
            verify_assertion(&cd, &auth, &sig, key.as_bytes(), 9, &expect()),
            Err(Reject::Counter)
        );
    }

    #[test]
    fn the_challenge_helper_uses_base64url_without_padding() {
        // защита от регрессии: вызовы выдаёт сервер в этом же виде
        assert_eq!(URL_SAFE_NO_PAD.decode(CHALLENGE).unwrap().len(), 32);
    }
}
