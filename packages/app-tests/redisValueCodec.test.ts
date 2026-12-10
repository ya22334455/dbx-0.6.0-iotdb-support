import { strict as assert } from "node:assert";
import test from "node:test";
import { gzipSync, zstdCompressSync } from "node:zlib";
import { encode } from "@msgpack/msgpack";
import { decodeRedisValue, redisStoredBytesToDisplay } from "../../apps/desktop/src/lib/redisValueCodec.ts";

test("decodes hex and base64 text", async () => {
  assert.equal((await decodeRedisValue(Buffer.from("hello").toString("hex"), false, ["hex"])).text, "hello");
  assert.equal((await decodeRedisValue(Buffer.from("hello").toString("base64"), false, ["base64"])).text, "hello");
});

test("decodes gzip after base64 and from the binary display", async () => {
  const gzipped = gzipSync(Buffer.from("hello"));
  const wrapped = await decodeRedisValue(gzipped.toString("base64"), false, ["base64", "gzip"]);
  assert.equal(wrapped.text, "hello");

  const shown = redisStoredBytesToDisplay(gzipped);
  assert.equal(shown.binary, true);
  assert.equal((await decodeRedisValue(shown.text, true, ["gzip"])).text, "hello");
});

test("decodes zstd and MessagePack payloads", async () => {
  const compressed = zstdCompressSync(Buffer.from("hello"));
  const shown = redisStoredBytesToDisplay(compressed);
  assert.equal((await decodeRedisValue(shown.text, shown.binary, ["zstd"])).text, "hello");

  const packed = Buffer.from(encode({ name: "Ada" }));
  const packedShown = redisStoredBytesToDisplay(packed);
  assert.equal(
    (await decodeRedisValue(packedShown.text, packedShown.binary, ["msgpack"])).text,
    '{\n  "name": "Ada"\n}',
  );
});

test("rejects invalid codecs without changing plain text when none are selected", async () => {
  assert.deepEqual(await decodeRedisValue("plain", false, []), { text: "plain", binary: false });
  await assert.rejects(() => decodeRedisValue("zz", false, ["hex"]), /invalid hex/);
  await assert.rejects(() => decodeRedisValue("@@@", false, ["base64"]), /invalid base64/);
});
