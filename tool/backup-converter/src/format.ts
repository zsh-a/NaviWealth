import sodium from "libsodium-wrappers-sumo";
import { check, ConversionError, issueOf } from "./errors.ts";

const encode = new TextEncoder();
const decode = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true });
const kdf = { kdf: "argon2id", memory_kib: 32768, passes: 3, lanes: 1 };
const variant = () => sodium.base64_variants.ORIGINAL;
const view = (bytes: Uint8Array) => new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);

function join(...fields: Uint8Array[]) {
  const bytes = new Uint8Array(fields.reduce((n, field) => n + field.length, 0));
  let pos = 0;
  for (const field of fields) {
    bytes.set(field, pos);
    pos += field.length;
  }
  return bytes;
}
function size(length: number) {
  check(length <= 0xffffffff);
  const bytes = new Uint8Array(4);
  view(bytes).setUint32(0, length, true);
  return bytes;
}

function key(passphrase: Uint8Array, salt: Uint8Array) {
  return sodium.crypto_pwhash(
    32,
    passphrase,
    salt,
    kdf.passes,
    kdf.memory_kib * 1024,
    sodium.crypto_pwhash_ALG_ARGON2ID13,
  );
}

const chunk = 1024 * 1024;
const overhead = 17;

export function open(file: Uint8Array, passphrase: Uint8Array, version: 2 | 3 | 4) {
  check(file.length >= 9 && decode.decode(file.subarray(0, 4)) === "NWBK", "version");
  check(file[4] === version, file[4] === 4 ? "current" : "version");
  const length = view(file).getUint32(5, true);
  check(length > 0 && length <= 65536 && 9 + length + 16 <= file.length);
  const header = file.subarray(9, 9 + length);
  const h = JSON.parse(decode.decode(header));
  check(
    h?.schema === (version === 2 ? 67 : 1) &&
      Object.entries(kdf).every(([field, value]) => h[field] === value),
    "version",
  );
  const salt = sodium.from_base64(h.salt, variant());
  const nonce = sodium.from_base64(h.nonce, variant());
  check(salt.length === 16 && nonce.length === 24);
  const secret = key(passphrase, salt);
  try {
    if (version === 4) {
      const state = sodium.crypto_secretstream_xchacha20poly1305_init_pull(nonce, secret);
      const aad = join(file.subarray(0, 5), header);
      const body = file.subarray(9 + length);
      const frames = Math.ceil(body.length / (chunk + overhead));
      const output = new Uint8Array(body.length - frames * overhead);
      for (let i = 0; i < frames; i++) {
        const frame = body.subarray(i * (chunk + overhead), (i + 1) * (chunk + overhead));
        const part = sodium.crypto_secretstream_xchacha20poly1305_pull(state, frame, aad);
        const last = i === frames - 1;
        check(part && (part.message.length < chunk) === last);
        check(part.tag === (last
          ? sodium.crypto_secretstream_xchacha20poly1305_TAG_FINAL
          : sodium.crypto_secretstream_xchacha20poly1305_TAG_MESSAGE));
        output.set(part.message, i * chunk);
      }
      return output;
    }
    return sodium.crypto_aead_xchacha20poly1305_ietf_decrypt(
      null,
      file.subarray(9 + length),
      join(file.subarray(0, 5), header),
      nonce,
      secret,
    );
  } catch (error) {
    if (issueOf(error) === "memory") throw error;
    throw new ConversionError("auth");
  } finally {
    sodium.memzero(secret);
  }
}

export function seal(database: Uint8Array, photos: Uint8Array, passphrase: Uint8Array) {
  const salt = sodium.randombytes_buf(16);
  const secret = key(passphrase, salt);
  const bundle = join(encode.encode("NWBD"), size(database.length), database, photos);
  try {
    const stream = sodium.crypto_secretstream_xchacha20poly1305_init_push(secret);
    const header = encode.encode(
      JSON.stringify({
        ...kdf,
        salt: sodium.to_base64(salt, variant()),
        nonce: sodium.to_base64(stream.header, variant()),
        created_at_ms: Date.now(),
        schema: 1,
      }),
    );
    const prefix = encode.encode("NWBK\x04");
    const aad = join(prefix, header);
    const frames = Math.floor(bundle.length / chunk) + 1;
    const sealed = new Uint8Array(9 + header.length + bundle.length + frames * overhead);
    sealed.set(join(prefix, size(header.length), header));
    let offset = 9 + header.length;
    for (let pos = 0; pos <= bundle.length; pos += chunk) {
      const part = bundle.subarray(pos, pos + chunk);
      const tag = part.length < chunk
        ? sodium.crypto_secretstream_xchacha20poly1305_TAG_FINAL
        : sodium.crypto_secretstream_xchacha20poly1305_TAG_MESSAGE;
      const frame = sodium.crypto_secretstream_xchacha20poly1305_push(stream.state, part, aad, tag);
      sealed.set(frame, offset);
      offset += frame.length;
    }
    const verified = open(sealed, passphrase, 4);
    try {
      check(sodium.memcmp(bundle, verified));
      return sealed;
    } finally {
      verified.fill(0);
    }
  } finally {
    sodium.memzero(secret);
    bundle.fill(0);
  }
}

// Preserve the original photo section byte for byte, including its count.
export function unpack(bytes: Uint8Array) {
  check(bytes.length >= 12 && decode.decode(bytes.subarray(0, 4)) === "NWBD");
  const data = view(bytes);
  const end = 8 + data.getUint32(4, true);
  check(end + 4 <= bytes.length);
  const count = data.getUint32(end, true);
  const names = new Set<string>();
  let pos = end + 4;
  for (let i = 0; i < count; i++) {
    check(pos + 2 <= bytes.length);
    const length = data.getUint16(pos, true);
    pos += 2;
    check(length > 0 && length <= 128 && pos + length + 4 <= bytes.length);
    const name = decode.decode(bytes.subarray(pos, pos + length));
    check(!name.startsWith(".") && !/[^A-Za-z0-9_.-]/.test(name) && !names.has(name));
    names.add(name);
    pos += length;
    const photoLength = data.getUint32(pos, true);
    check(photoLength > 0 && photoLength <= 2 * 1024 * 1024);
    pos += 4 + photoLength;
  }
  check(pos === bytes.length);
  return { raw: bytes.subarray(8, end), photos: bytes.subarray(end), count };
}
