/** Runs the app's commands (web/) away from the page, so that it stays smooth while they calculate. A command that
 *  misses a kept file or something from the web says so; it is got here and the command runs again (web/src/page.rs). */
import snapshotFile from "../../src-tauri/data/snapshot.json?url";
import program from "../../web/app.wasm?url";
import { openStore, readFile, writeFiles } from "./store";

interface Program {
  memory: WebAssembly.Memory;
  room(length: number): number;
  files(at: number, length: number): void;
  give(command: number, question: number, questionLength: number, status: number, at: number, length: number): void;
  start(command: number, now: number, at: number, length: number): void;
  run(command: number, now: number, at: number, length: number): void;
  left(): number;
  length(): number;
}

/** What was found for a question: 200 with its contents, 0 with why there are none, or the status of the answer. */
type Found = [status: number, contents: Uint8Array];

const SERVICE = "https://api.deadlock-api.com/v1";
/** How long an address may take, and how many are asked at once. */
const TIMEOUT_MS = 90_000;
const AT_ONCE = 4;
/** How long the service may read a replay, and how often it is asked whether it is done. */
const REPLAY_WAIT_MS = 240_000;
const REPLAY_POLL_MS = 4_000;
/** A command that still misses something after this many runs would go on forever. */
const MOST_RUNS = 60;

const NOTHING = new Uint8Array();
const words = new TextEncoder();
const bytes = (text: string) => words.encode(text);
const text = (contents: Uint8Array) => new TextDecoder().decode(contents);
const seconds = () => Math.floor(Date.now() / 1000);

let wasm: Program;
let compiled: WebAssembly.Module;
let snapshot: Uint8Array;
let kept: Map<string, number>;
let last = 0;

function put(contents: Uint8Array): [at: number, length: number] {
  const at = wasm.room(contents.length);
  new Uint8Array(wasm.memory.buffer, at, contents.length).set(contents);
  return [at, contents.length];
}

/** The texts the program left. */
function left(): Uint8Array[] {
  const [at, view] = [wasm.left(), new DataView(wasm.memory.buffer, wasm.left(), wasm.length())];
  const out: Uint8Array[] = [];
  for (let i = 0; i < view.byteLength; ) {
    const length = view.getUint32(i, true);
    out.push(new Uint8Array(wasm.memory.buffer, at + i + 4, length).slice());
    i += 4 + length;
  }
  return out;
}

let free = AT_ONCE;
const queue: (() => void)[] = [];

/** An address's answer, when its turn comes. */
async function ask(url: string, options?: RequestInit): Promise<Found> {
  if (free > 0) free--;
  else await new Promise<void>((go) => queue.push(go));
  try {
    const answer = await fetch(url, { ...options, signal: AbortSignal.timeout(TIMEOUT_MS) });
    return answer.ok ? [200, new Uint8Array(await answer.arrayBuffer())] : [answer.status, NOTHING];
  } catch (e) {
    return [0, bytes(e instanceof Error ? e.message : String(e))];
  } finally {
    const next = queue.shift();
    if (next) next();
    else free++;
  }
}

/** Addresses being asked: two commands that want the same one share its answer. */
const asking = new Map<string, Promise<Found>>();

function shared(url: string): Promise<Found> {
  let answer = asking.get(url);
  if (!answer) {
    answer = ask(url).finally(() => asking.delete(url));
    asking.set(url, answer);
  }
  return answer;
}

/** The answer to a query against a match's replay: the service reads the replay first, about a minute. */
async function askReplay(match: number, query: string): Promise<Found> {
  const failed = (why: string): Found => [0, bytes(why)];
  const asked = (found: Found, missing: string, busy: string) =>
    failed(found[0] === 404 ? missing : found[0] === 429 ? busy : `Download failed: ${found[0] === 0 ? text(found[1]) : `status code ${found[0]}`}`);
  const body = JSON.stringify({ match_id: match, query, format: "ndjson" });
  const job = await ask(`${SERVICE}/matches/demo/query`, { method: "POST", headers: { "content-type": "application/json" }, body });
  if (job[0] !== 200) {
    return asked(job, "This match has no replay. Valve keeps the replays of only some matches.", "The replay service is rate limiting requests. Try again in a moment.");
  }
  const { job_id } = JSON.parse(text(job[1]));
  if (!job_id) return failed("The statistics service answered in an unexpected form: no job");
  for (const end = Date.now() + REPLAY_WAIT_MS; ; await new Promise((go) => setTimeout(go, REPLAY_POLL_MS))) {
    const answer = await ask(`${SERVICE}/matches/demo/query/${job_id}`);
    if (answer[0] !== 200) return asked(answer, "The replay query was lost.", "The match service is rate limiting requests. Try again in a moment.");
    const { status, result_url, error } = JSON.parse(text(answer[1]));
    if (status === "done") return result_url ? ask(result_url) : failed("The replay query finished without a result.");
    if (status === "failed" || status === "error") return failed(`The replay couldn't be read: ${JSON.stringify(error ?? "")}`);
    if (Date.now() > end) return failed("The replay took too long to read. Try again in a few minutes.");
  }
}

/** What a command misses, got: its first letter says what it is (web/src/page.rs). */
async function found(question: string): Promise<Found> {
  const what = question.slice(1);
  if (question[0] === "F") {
    const contents = await readFile(what);
    return contents ? [200, contents] : [404, NOTHING];
  }
  if (question[0] === "U") return shared(what);
  const space = what.indexOf(" ");
  return askReplay(Number(what.slice(0, space)), what.slice(space + 1)).catch((e) => [0, bytes(`Download failed: ${e}`)]);
}

/** Runs a command until it misses nothing. Its answer is JSON; what it wrote is kept. */
async function finished(run: (command: number, now: number) => void): Promise<string> {
  const command = ++last;
  for (let runs = 0; runs < MOST_RUNS; runs++) {
    const now = seconds();
    run(command, now);
    const [how, ...rest] = left();
    if (text(how) === "misses") {
      await Promise.all(
        rest.map(async (question) => {
          const [status, contents] = await found(text(question));
          wasm.give(command, ...put(question), status, ...put(contents));
        }),
      );
      continue;
    }
    const [answer, ...written] = rest;
    const files: [string, Uint8Array | null][] = [];
    for (let i = 0; i < written.length; i += 2) {
      const name = text(written[i]);
      const path = name.slice(1);
      files.push([path, name[0] === "+" ? written[i + 1] : null]);
      if (name[0] === "+") kept.set(path, now);
      else kept.delete(path);
    }
    if (files.length) writeFiles(files, now);
    if (text(how) === "failed") throw text(answer);
    return text(answer);
  }
  throw "Download failed: it never finished.";
}

async function begin() {
  wasm = (await WebAssembly.instantiate(compiled)).exports as unknown as Program;
  wasm.files(...put(bytes([...kept].map(([path, written]) => `${written} ${path}`).join("\n"))));
  await finished((command, now) => wasm.start(command, now, ...put(snapshot)));
}

const whole = async (url: string) => {
  const answer = await fetch(url);
  if (!answer.ok) throw new Error(`${url}: ${answer.status}`);
  return answer.arrayBuffer();
};

let ready = (async () => {
  let data: ArrayBuffer;
  [kept, compiled, data] = await Promise.all([openStore(), whole(program).then((file) => WebAssembly.compile(file)), whole(snapshotFile)]);
  snapshot = new Uint8Array(data);
  await begin();
})();

async function command(name: string, args: string): Promise<string> {
  await ready;
  try {
    return await finished((command, now) => wasm.run(command, now, ...put(bytes(`${name}\n${args}`))));
  } catch (e) {
    if (!(e instanceof WebAssembly.RuntimeError)) throw e;
    // The program broke down: it says why, and a new one takes over.
    const why = text(new Uint8Array(wasm.memory.buffer, wasm.left(), wasm.length()));
    ready = begin();
    throw why || e.message;
  }
}

const page = self as unknown as Worker;
page.onmessage = async ({ data: [id, name, args] }: MessageEvent<[number, string, string]>) => {
  try {
    page.postMessage([id, await command(name, args)]);
  } catch (e) {
    page.postMessage([id, null, e instanceof Error ? e.message : String(e)]);
  }
};
