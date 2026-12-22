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
            Self::Acc => acc::encode_frame(value).map_err(|e| CodecError::Encode(e.to_string())),
        }
    }

    pub fn decode<T: DeserializeOwned + acc::Decode>(&self, bytes: &[u8]) -> Result<T, CodecError> {
        match self {
            Self::Json => {
                serde_json::from_slice(bytes).map_err(|e| CodecError::Decode(e.to_string()))
            }
            Self::Acc => acc::decode_frame(bytes).map_err(|e| CodecError::Decode(e.to_string())),
        }
    }

    /// Receive-side auto-detect: the frame's first significant byte decides the wire format,
    /// independent of this codec's pinned send format. A frame is an **action list** (ADR 0021
    /// decision 6), so the accepted shapes are a JSON array ('[') and an `acc` framed message
    /// (its version byte, `acc::VERSION`). A JSON map ('{') is refused with a message that
    /// names the reason instead of surfacing as a serde error.
    pub fn decode_auto<T: DeserializeOwned + acc::Decode>(
        &self,
        bytes: &[u8],
    ) -> Result<T, CodecError> {
        // `acc::VERSION` is 10 (`0x0a`), which is also ASCII newline, so a binary frame can
        // look like leading JSON whitespace. Try the acc frame first when the first byte is
        // the version, then fall back to JSON detection — this keeps both the valid acc frame
        // and a pretty-printed JSON array with a leading newline working.
        let acc_error = if bytes.first() == Some(&acc::VERSION) {
            match acc::decode_frame(bytes) {
                Ok(value) => return Ok(value),
                Err(e) => Some(e),
            }
        } else {
            None
        };
        // A JSON frame may carry leading whitespace (a hand-written sender); serde_json
        // accepts it, so decide on the first significant byte.
        let start = bytes.iter().position(|b| !b.is_ascii_whitespace());
        let json_result = match start.and_then(|i| bytes.get(i).map(|b| (i, *b))) {
            Some((_, b'[')) => Self::decode_json(bytes),
            Some((_, b'{')) => Err(Self::envelope()),
            _ => Err(CodecError::Decode("frame not json/acc".into())),
        };
        match (json_result, acc_error) {
            (Ok(value), _) => Ok(value),
            (Err(_), Some(e)) => Err(CodecError::Decode(e.to_string())),
            (Err(e), None) => Err(e),
        }
    }

    /// The refusal for a `Message`-style envelope (map), which is the host's shape, not a frame.
    fn envelope() -> CodecError {
        CodecError::Decode(
            "frame is an envelope (map), not an action list — the envelope belongs to the host"
                .into(),
        )
    }

    fn decode_json<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, CodecError> {
        serde_json::from_slice(bytes).map_err(|e| CodecError::Decode(e.to_string()))
    }
}
