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
// `stage toacc` in fluxen/core: the same encoder the reflux SDK golden comes from.
const DOWNLINK_FRAME = hex(
  "0300000004018ef914000576616c7565c9000764656661756c742668690304726f777300012004027231018ef915000576616c7565d9000764656661756c74366f6e651604726f77730272311e2f6368696c6472656e2f302f736c6f742f76616c75652f64656661756c74011621",
);
const DOWNLINK_VALUE = [
  {
    action: "create",
    slot: "",
    data: { type: "frame", children: [{ type: "text", slot: { value: { default: "hi" } } }] },
  },
  {
    action: "append",
    slot: "rows",
    data: {
      type: "frame",
      id: "r1",
      children: [{ type: "text", slot: { value: { default: "one" } } }],
    },
  },
  {
    action: "patch",
    slot: "rows",
    id: "r1",
    path: "/children/0/slot/value/default",
    op: "append",
    value: "!",
  },
];

const UPLINK_FRAME = hex("010268690137590001611202");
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
  assert.equal(dec.decode(DOWNLINK_FRAME.subarray(0, 5), DOWNLINK).ok, false);
  assert.equal(dec.decode(new Uint8Array(0), AUTO).ok, false);
  const wrongMode = dec.decode(DOWNLINK_FRAME, UPLINK);
  assert.equal(wrongMode.ok, false);
  assert.match(wrongMode.error, /^uplink:/);
}
{
  // The value layer (what addon modules exchange) decodes the same bytes the JS module decoders read.
  // `encode_value_bytes` for {"a": 1} is still a generic value, but the payload length
  // and tag layout follow the storage-first variant layer.
  const r = dec.decodeValue(Uint8Array.from([0x59, 0x00, 0x01, 0x61, 0x12, 0x02]));
  assert.equal(r.ok, true, JSON.stringify(r));
  assert.deepEqual(r.value, { a: 1 });
  assert.equal(dec.decodeValue(Uint8Array.from([0xff])).ok, false);
}

console.log("decoder tests OK");
