// 最小 acc 值层解码/编码器（ADR 0080 的通用值层，宿主 acc::encode_value_bytes /
// acc::decode_value_bytes 的模块侧对端）：1 字节类型标签 + 载荷。
//   0 null · 1 false · 2 true · 3 int(zigzag varint) · 4 uint(varint)
//   5 f64(LE 8B) · 6 str(len varint + utf8) · 7 bytes(保留) · 8 array · 9 map
// 对象键是长度前缀 UTF-8 字符串（不带类型标签）；整数/长度都是 LEB128 varint，
// 有符号整数先 zigzag。未知标签抛错（fail-loud，对齐宿主惯例）。

const TD = new TextDecoder();
const TE = new TextEncoder();

export function decode(bytes) {
  const u8 = bytes instanceof Uint8Array ? bytes : new Uint8Array(bytes);
  const dv = new DataView(u8.buffer, u8.byteOffset, u8.byteLength);
  let p = 0;

  const varint = () => {
    let v = 0n;
    let shift = 0n;
    for (;;) {
      if (p >= u8.length) throw new Error("acc: eof in varint");
      const b = u8[p++];
      v |= BigInt(b & 0x7f) << shift;
      if ((b & 0x80) === 0) break;
      shift += 7n;
      if (shift > 63n) throw new Error("acc: varint overflow");
    }
    return Number(v);
  };
  const str = () => {
    const n = varint();
    if (p + n > u8.length) throw new Error("acc: eof in string");
    const s = TD.decode(u8.subarray(p, p + n));
    p += n;
    return s;
  };
  const value = () => {
    if (p >= u8.length) throw new Error("acc: eof in value");
    const tag = u8[p++];
    switch (tag) {
      case 0: return null;
      case 1: return false;
      case 2: return true;
      case 3: {
        const z = varint();
        return z % 2 === 0 ? z / 2 : -(z + 1) / 2;
      }
      case 4: return varint();
      case 5: {
        if (p + 8 > u8.length) throw new Error("acc: eof in f64");
        const f = dv.getFloat64(p, true);
        p += 8;
        return f;
      }
      case 6: return str();
      case 7: {
        const n = varint();
        if (p + n > u8.length) throw new Error("acc: eof in bytes");
        const out = u8.slice(p, p + n);
        p += n;
        return out;
      }
      case 8: {
        const n = varint();
        const out = new Array(n);
        for (let i = 0; i < n; i++) out[i] = value();
        return out;
      }
      case 9: {
        const n = varint();
        const out = {};
        for (let i = 0; i < n; i++) {
          const k = str();
          out[k] = value();
        }
        return out;
      }
      default: throw new Error("acc: bad tag " + tag);
    }
  };

  const v = value();
  if (p !== u8.length) throw new Error("acc: trailing bytes");
  return v;
}

export function encode(value) {
  const out = [];
  const varint = (n) => {
    let v = BigInt(n);
    for (;;) {
      let b = Number(v & 0x7fn);
      v >>= 7n;
      if (v > 0n) b |= 0x80;
      out.push(b);
      if (v === 0n) break;
    }
  };
  const zigzag = (n) => varint(n >= 0 ? n * 2 : -n * 2 - 1);
  const str = (s) => {
    const b = TE.encode(s);
    varint(b.length);
    for (const x of b) out.push(x);
  };
  const put = (v) => {
    if (v === null || v === undefined) out.push(0);
    else if (v === false) out.push(1);
    else if (v === true) out.push(2);
    else if (typeof v === "number") {
      if (Number.isSafeInteger(v)) {
        out.push(3);
        zigzag(v);
      } else {
        out.push(5);
        const buf = new ArrayBuffer(8);
        new DataView(buf).setFloat64(0, v, true);
        for (const x of new Uint8Array(buf)) out.push(x);
      }
    } else if (typeof v === "string") {
      out.push(6);
      str(v);
    } else if (v instanceof Uint8Array) {
      out.push(7);
      varint(v.length);
      for (const x of v) out.push(x);
    } else if (Array.isArray(v)) {
      out.push(8);
      varint(v.length);
      for (const item of v) put(item);
    } else if (typeof v === "object") {
      const keys = Object.keys(v);
      out.push(9);
      varint(keys.length);
      for (const k of keys) {
        str(k);
        put(v[k]);
      }
    } else {
      throw new Error("acc: cannot encode " + typeof v);
    }
  };
  put(value);
  return new Uint8Array(out);
}
