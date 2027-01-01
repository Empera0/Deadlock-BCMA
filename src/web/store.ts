/** The files the app keeps in the browser: their contents by path, and when each was written (seconds since 1970). Two
 *  tables, so that starting reads the list without the contents. */

const NAME = "deadlock-bcma";

/** Null when the browser keeps nothing (a private window, blocked storage): the files then last until the page closes. */
let db: IDBDatabase | null = null;
const unkept = new Map<string, Uint8Array>();

function done<T>(request: IDBRequest<T>): Promise<T> {
  return new Promise((ok, fail) => {
    request.onsuccess = () => ok(request.result);
    request.onerror = () => fail(request.error);
  });
}

/** Opens the store and lists its files with the time each was written. */
export async function openStore(): Promise<Map<string, number>> {
  try {
    const request = indexedDB.open(NAME, 1);
    request.onupgradeneeded = () => {
      request.result.createObjectStore("contents");
      request.result.createObjectStore("written");
    };
    db = await done(request);
    const written = db.transaction("written").objectStore("written");
    const [paths, times] = await Promise.all([done(written.getAllKeys()), done<number[]>(written.getAll())]);
    return new Map(paths.map((path, i) => [String(path), times[i]]));
  } catch {
    db = null;
    return new Map();
  }
}

export async function readFile(path: string): Promise<Uint8Array | undefined> {
  const now = unkept.get(path);
  if (now || !db) return now;
  return done<Uint8Array | undefined>(db.transaction("contents").objectStore("contents").get(path)).catch(() => undefined);
}

/** Writes files, and removes the ones without contents. What was read before this is answered first, and what is read
 *  after it sees the new contents. */
export function writeFiles(files: [path: string, contents: Uint8Array | null][], now: number) {
  for (const [path, contents] of files) {
    if (contents) unkept.set(path, contents);
    else unkept.delete(path);
  }
  if (!db) return;
  const writing = db.transaction(["contents", "written"], "readwrite");
  const [all, written] = [writing.objectStore("contents"), writing.objectStore("written")];
  for (const [path, contents] of files) {
    if (contents) {
      all.put(contents, path);
      written.put(now, path);
    } else {
      all.delete(path);
      written.delete(path);
    }
  }
  // Once it is on the disk it can be read from there. One that did not fit stays until the page closes.
  writing.oncomplete = () => {
    for (const [path, contents] of files) if (contents && unkept.get(path) === contents) unkept.delete(path);
  };
}
