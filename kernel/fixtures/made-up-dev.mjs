#!/usr/bin/env node
// A made-up DEV for the scratch Product of the tests and the demonstration: one product screen
// (fixtures/dev-page/index.html) and /version, which answers the commit a file names, so a test can hold DEV
// behind and then let it catch up by writing that file. Node only, no packages. It listens on 127.0.0.1.
//
//   node made-up-dev.mjs --port 8792 --provost http://127.0.0.1:8791 --commit-file <file> [--task TSK-3]
//
// --port 0 takes a free port. The line "listening <port>" is printed once it serves. --task is the Task whose
// mark the page's second block carries.

import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";

const NAMES = ["port", "provost", "commit-file", "task"];

function settings(words) {
  const given = { port: "0", task: "TSK-3" };
  for (let at = 0; at < words.length; at += 2) {
    const name = words[at].replace(/^--/, "");
    if (!words[at].startsWith("--") || !NAMES.includes(name) || words[at + 1] === undefined) {
      throw new Error(`not understood: ${words[at]} (it takes --port, --provost, --commit-file and --task, each with a value)`);
    }
    given[name] = words[at + 1];
  }
  for (const needed of ["provost", "commit-file"]) {
    if (given[needed] === undefined) throw new Error(`--${needed} is missing`);
  }
  if (!/^https?:\/\/[A-Za-z0-9.:\[\]-]+$/.test(given.provost)) throw new Error("--provost is Provost's address, such as http://127.0.0.1:8791");
  if (!/^(TSK|FEA)-\d+$/.test(given.task)) throw new Error("--task is a Task's id, such as TSK-3");
  if (!/^\d+$/.test(given.port)) throw new Error("--port is a number");
  return given;
}

let given;
try {
  given = settings(process.argv.slice(2));
} catch (error) {
  console.error(`made-up-dev: ${error.message}`);
  process.exit(2);
}

const page = fileURLToPath(new URL("./dev-page/index.html", import.meta.url));

function answer(response, status, type, body) {
  response.writeHead(status, { "content-type": type, "cache-control": "no-store" });
  response.end(body);
}

const server = createServer(async (request, response) => {
  const path = new URL(request.url, "http://made-up").pathname;
  if (request.method !== "GET") return answer(response, 405, "text/plain; charset=utf-8", "This made-up DEV only answers GET.\n");
  try {
    if (path === "/version") {
      const commit = (await readFile(given["commit-file"], "utf8")).trim();
      return answer(response, 200, "text/plain; charset=utf-8", `${commit}\n`);
    }
    if (path === "/") {
      const html = (await readFile(page, "utf8")).replaceAll("__PROVOST__", given.provost).replaceAll("__TASK__", given.task);
      return answer(response, 200, "text/html; charset=utf-8", html);
    }
    return answer(response, 404, "text/plain; charset=utf-8", "Nothing is here.\n");
  } catch (error) {
    // The commit's file is not written yet, or the page cannot be read: DEV says it cannot answer.
    return answer(response, 503, "text/plain; charset=utf-8", `This made-up DEV cannot answer: ${error.message}\n`);
  }
});

server.on("error", (error) => {
  console.error(`made-up-dev: ${error.message}`);
  process.exit(1);
});
server.listen(Number(given.port), "127.0.0.1", () => console.log(`listening ${server.address().port}`));
for (const signal of ["SIGTERM", "SIGINT"]) process.on(signal, () => {
  server.close(() => process.exit(0));
  server.closeAllConnections();
});
