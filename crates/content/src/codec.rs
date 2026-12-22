use serde::{Serialize, de::DeserializeOwned};
use std::str::FromStr;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum CodecError {
    #[error("Serialization failed: {0}")]
    Encode(String),
    #[error("Deserialization failed: {0}")]
    Decode(String),
    #[error("Unsupported codec type: {0}")]
    Unsupported(String),
}

/// The two codecs on the wire (ADR 0080): text JSON (the readable form and the compatibility
/// form) and `acc`, the schema-driven binary format. CBOR is retired — see
/// `docs/decisions/0080-the-binary-wire-is-a-schema-driven-encoding.md`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Deserialize)]
pub enum CodecType {
    Json,
    #[default]
    Acc,
}

impl FromStr for CodecType {
    type Err = CodecError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().trim() {
            "json" => Ok(Self::Json),
            "acc" => Ok(Self::Acc),
            _ => Err(CodecError::Unsupported(s.into())),
        }
    }
}

/// For runtime execution (replaces Box<dyn Codec>)
#[derive(Debug, Clone)]
pub enum ActiveCodec {
    Json,
    Acc,
}

/// Encode one value as raw acc bytes: no frame version byte (fluxen ADR 0084).
pub fn encode_acc<T: acc::Encode>(value: &T) -> Result<Vec<u8>, acc::Error> {
    let mut w = acc::Writer::new();
    value.encode(&mut w)?;
    Ok(w.into_vec())
}

/// Decode one raw acc value; trailing bytes are refused.
pub fn decode_acc<T: acc::Decode>(bytes: &[u8]) -> Result<T, acc::Error> {
    let mut r = acc::Reader::new(bytes);
    let value = T::decode(&mut r)?;
    r.finish()?;
    Ok(value)
}

impl ActiveCodec {
    pub fn new(t: CodecType) -> Self {
        match t {
            CodecType::Json => Self::Json,
            CodecType::Acc => Self::Acc,
        }
    }

    /// Returns the config-level `CodecType` corresponding to this active codec.
    pub fn as_type(&self) -> CodecType {
        match self {
            Self::Json => CodecType::Json,
            Self::Acc => CodecType::Acc,
        }
    }

    pub fn encode<T: Serialize + acc::Encode>(&self, value: &T) -> Result<Vec<u8>, CodecError> {
        match self {
            Self::Json => serde_json::to_vec(value).map_err(|e| CodecError::Encode(e.to_string())),
            Self::Acc => encode_acc(value).map_err(|e| CodecError::Encode(e.to_string())),
        }
    }

    pub fn decode<T: DeserializeOwned + acc::Decode>(&self, bytes: &[u8]) -> Result<T, CodecError> {
        match self {
            Self::Json => {
                serde_json::from_slice(bytes).map_err(|e| CodecError::Decode(e.to_string()))
            }
            Self::Acc => decode_acc(bytes).map_err(|e| CodecError::Decode(e.to_string())),
        }
    }

}
