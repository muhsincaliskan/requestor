import { echoOf, parseCurl } from "./curl.js";

const SEND_MS = 650;
const ANSWER_MS = 600;
const FIRST_SEND_DELAY_MS = 700;
const HELP = "Start with curl and a URL, for example: curl https://api.example.test/orders";
const JSON_TOKEN = /("(?:\\.|[^"\\])*")(\s*:)?|\b(?:true|false|null)\b|-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?/g;

const demo = document.querySelector("[data-demo]");
const part = (name) => demo.querySelector(`[data-${name}]`);
const input = demo.querySelector("textarea");
const wait = (time) => new Promise((resolve) => setTimeout(resolve, time));

function span(attributes, text) {
  return Object.assign(document.createElement("span"), attributes, { textContent: text });
}

function markCommand(text, marks) {
  const pieces = [];
  let position = 0;
  for (const { role, start, end } of marks) {
    const marked = span({}, text.slice(start, end));
    marked.dataset.role = role;
    pieces.push(text.slice(position, start), marked);
    position = end;
  }
  part("marks").replaceChildren(...pieces, `${text.slice(position)}\n`);
}

function row(label, role, text) {
  const term = Object.assign(document.createElement("dt"), { textContent: label });
  const detail = Object.assign(document.createElement("dd"), { textContent: text });
  detail.dataset.role = role;
  return [term, detail];
}

function showParts(request) {
  if (!request) {
    const help = Object.assign(document.createElement("dd"), { className: "empty", textContent: HELP });
    part("parts").replaceChildren(help);
    return;
  }
  part("method").textContent = request.method;
  part("url").textContent = request.url;
  part("parts").replaceChildren(
    ...request.query.flatMap(([key, value]) => row("Param", "url", `${key} = ${value}`)),
    ...request.headers.flatMap(([key, value]) => row("Header", "header", `${key}: ${value}`)),
    ...request.form.flatMap(([key, value]) => row("Form", "body", `${key} = ${value}`)),
    ...(request.body ? row("Body", "body", request.body) : []),
  );
}

function kindOf(string, colon) {
  if (colon) return "key";
  return string ? "string" : "literal";
}

function showJson(value) {
  const text = JSON.stringify(value, null, 2);
  const pieces = [];
  let position = 0;
  for (const match of text.matchAll(JSON_TOKEN)) {
    const token = match[1] ?? match[0];
    pieces.push(text.slice(position, match.index), span({ className: kindOf(match[1], match[2]) }, token));
    position = match.index + token.length;
  }
  part("json").replaceChildren(...pieces, text.slice(position));
}

function refresh() {
  const request = parseCurl(input.value);
  markCommand(input.value, request?.marks ?? []);
  showParts(request);
  part("send").disabled = !request;
  return request;
}

function announce() {
  part("announcement").textContent = "Response received: 200 OK";
}

async function send(reducedMotion) {
  const request = refresh();
  if (!request || demo.dataset.phase) return;
  if (!reducedMotion) {
    demo.dataset.phase = "sending";
    await wait(SEND_MS);
    demo.dataset.phase = "answering";
    await wait(ANSWER_MS);
  }
  showJson(echoOf(request));
  delete demo.dataset.phase;
}

export function setUpDemo(reducedMotion) {
  input.addEventListener("input", refresh);
  part("send").addEventListener("click", () => send(reducedMotion).then(announce));
  input.addEventListener("keydown", (event) => {
    if (event.key !== "Enter" || !(event.metaKey || event.ctrlKey)) return;
    event.preventDefault();
    send(reducedMotion).then(announce);
  });
  showJson(echoOf(refresh()));
  if (!reducedMotion) setTimeout(() => send(false), FIRST_SEND_DELAY_MS);
}
