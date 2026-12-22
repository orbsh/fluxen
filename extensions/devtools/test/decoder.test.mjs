// Decoder wasm unit test (Node, no dependencies): `node extensions/devtools/test/decoder.test.mjs`
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { AUTO, DOWNLINK, UPLINK, createDecoderFromBytes } from "../decoder.js";

const here = path.dirname(fileURLToPath(import.meta.url));
const wasm = await readFile(path.join(here, "..", "acc_decoder.wasm"));
const dec = await createDecoderFromBytes(wasm);

const hex = (s) => Uint8Array.from(Buffer.from(s, "hex"));

// A three-action downlink frame (create frame + append row + patch row), printed by
// `stage toacc` in fluxen/core: the same golden bytes reflux pins in tests/test_acc.py.
const DOWNLINK_FRAME = hex(
  "0a03000000020190082668690304726f7773012002027231019008366f6e651604726f7773027231" +
    "1a2f6368696c6472656e2f302f736f757263652f64656661756c74011621",
);
const DOWNLINK_VALUE = [
  {
    action: "create",
    slot: "",
    data: { type: "frame", children: [{ type: "text", source: { default: "hi" } }] },
  },
  {
    action: "append",
    slot: "rows",
    data: {
      type: "frame",
      id: "r1",
      children: [{ type: "text", source: { default: "one" } }],
    },
  },
  {
    action: "patch",
    slot: "rows",
    id: "r1",
    path: "/children/0/source/default",
    op: "append",
    value: "!",
  },
];

const UPLINK_FRAME = hex("0a010268690137590001611202");
const UPLINK_VALUE = { dest: "hi", id: "7", data: { a: 1 } };

{
  const r = dec.decode(DOWNLINK_FRAME, DOWNLINK);
  assert.equal(r.ok, true, JSON.stringify(r));
  assert.deepEqual(r.value, DOWNLINK_VALUE);
}
{
  const r = dec.decode(UPLINK_FRAME, UPLINK);
  assert.equal(r.ok, true, JSON.stringify(r));
  assert.deepEqual(r.value, UPLINK_VALUE);
}
{
  // AUTO tries the downlink action list first, then the Outflow root.
  assert.deepEqual(dec.decode(DOWNLINK_FRAME, AUTO).value, DOWNLINK_VALUE);
  assert.deepEqual(dec.decode(UPLINK_FRAME, AUTO).value, UPLINK_VALUE);
}
{
  // JSON text is not acc; a short/truncated frame is refused instead of panicking.
  const notAcc = dec.decode(Uint8Array.from([0x5b, 0x5d]), AUTO);
  assert.equal(notAcc.ok, false);
  assert.match(notAcc.error, /first byte 0x5b/);
  assert.equal(dec.decode(DOWNLINK_FRAME.subarray(0, 5), DOWNLINK).ok, false);
  assert.equal(dec.decode(new Uint8Array(0), AUTO).ok, false);
  const wrongMode = dec.decode(DOWNLINK_FRAME, UPLINK);
  assert.equal(wrongMode.ok, false);
  assert.match(wrongMode.error, /^uplink:/);
}
{
  // The value layer (what addon modules exchange) decodes the same bytes the JS module decoders read.
  // `encode_value_bytes` for {"a": 1} in wire v10 is still a generic value, but the payload length
  // and tag layout follow the v10 variant layer.
  const r = dec.decodeValue(Uint8Array.from([0x59, 0x00, 0x01, 0x61, 0x12, 0x02]));
  assert.equal(r.ok, true, JSON.stringify(r));
  assert.deepEqual(r.value, { a: 1 });
  assert.equal(dec.decodeValue(Uint8Array.from([0xff])).ok, false);
}

console.log("decoder tests OK");
