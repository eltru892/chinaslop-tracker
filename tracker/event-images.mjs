import { createHash, randomUUID } from 'node:crypto';
import * as fs from 'node:fs/promises';
import path from 'node:path';

const types = ['image/png', 'image/jpeg', 'image/webp'];
async function store(directory, file, result) {
  await fs.mkdir(directory, { recursive: true });
  const temp = file + '.' + randomUUID();
  try {
    await fs.writeFile(
      temp,
      Buffer.concat([Buffer.from([types.indexOf(result.type)]), result.bytes]),
    );
    await fs.rename(temp, file);
  } finally {
    await fs.unlink(temp).catch(() => {});
  }
  const files = (await fs.readdir(directory)).filter((name) => /^[a-f0-9]{64}\.art$/.test(name));
  const entries = await Promise.all(
    files.map(async (name) => {
      const target = path.join(directory, name);
      return { target, stat: await fs.stat(target) };
    }),
  );
  let total = 0;
  for (const [i, { target, stat }] of entries
    .sort((a, b) => b.stat.mtimeMs - a.stat.mtimeMs)
    .entries()) {
    total += stat.size;
    if (i >= 128 || total > 64 * 1024 * 1024) await fs.unlink(target);
  }
}

// Public official artwork only; account credentials are never forwarded.
const hosts = new Set([
  'upload-os-bbs.hoyolab.com',
  'act-webstatic.hoyolab.com',
  'act-webstatic.hoyoverse.com',
  'act-webstatic.mihoyo.com',
  'web-static.hg-cdn.com',
]);
export function createEventImageLoader({
  directory,
  fetcher = fetch,
  clock = Date.now,
  maxBytes = 8 * 1024 * 1024,
  cacheBytes = 8 * 1024 * 1024,
} = {}) {
  const cache = new Map(),
    pending = new Map();
  let storedBytes = 0;
  return async function load(value, { thumbnail = false } = {}) {
    let url;
    try {
      url = new URL(value);
    } catch {
      throw new Error('Invalid artwork URL.');
    }
    if (
      url.protocol !== 'https:' ||
      !hosts.has(url.hostname) ||
      url.username ||
      url.password ||
      (url.port && url.port !== '443')
    )
      throw new Error('Unsupported artwork host.');
    // HoYoLAB's official CDN supports resizing; other hosts retain their original artwork.
    if (thumbnail && url.hostname === 'upload-os-bbs.hoyolab.com') {
      url.searchParams.set('x-oss-process', 'image/resize,w_640/quality,q_75/format,webp');
    }
    const key = url.href,
      old = cache.get(key);
    if (old && clock() - old.at < 3600000) {
      cache.delete(key);
      cache.set(key, old);
      return old;
    }
    if (old) {
      cache.delete(key);
      storedBytes -= old.bytes.length;
    }
    if (pending.has(key)) return pending.get(key);
    const promise = (async () => {
      const file =
        directory &&
        thumbnail &&
        path.join(
          directory,
          createHash('sha256')
            .update(Math.floor(clock() / 604800000) + ':' + key)
            .digest('hex') + '.art',
        );
      if (file) {
        try {
          const data = await fs.readFile(file);
          if (types[data[0]] && data.length > 1 && data.length <= maxBytes + 1)
            return { bytes: data.subarray(1), type: types[data[0]], at: clock() };
        } catch {
          /* A missing or unreadable cache falls through to the CDN. */
        }
      }
      const response = await fetcher(key, {
        headers: { Accept: 'image/png,image/jpeg,image/webp' },
        redirect: 'error',
        signal: AbortSignal.timeout(12000),
      });
      const type = response.headers.get('content-type')?.split(';')[0];
      if (!response.ok || !types.includes(type))
        throw new Error('Official artwork is unavailable.');
      if (Number(response.headers.get('content-length')) > maxBytes)
        throw new Error('Artwork exceeds the size limit.');
      const reader = response.body.getReader(),
        chunks = [];
      let size = 0;
      while (true) {
        const { done, value } = await reader.read();
        if (done) break;
        size += value.byteLength;
        if (size > maxBytes) {
          await reader.cancel();
          throw new Error('Artwork exceeds the size limit.');
        }
        chunks.push(value);
      }
      const result = { bytes: Buffer.concat(chunks), type, at: clock() };
      if (file) await store(directory, file, result).catch(() => {});
      if (size <= cacheBytes) {
        while (storedBytes + size > cacheBytes && cache.size) {
          const oldest = cache.keys().next().value;
          storedBytes -= cache.get(oldest).bytes.length;
          cache.delete(oldest);
        }
        cache.set(key, result);
        storedBytes += size;
      }
      return result;
    })().finally(() => pending.delete(key));
    pending.set(key, promise);
    return promise;
  };
}
