import assert from "node:assert/strict";
import { test } from "node:test";
import { echoOf, parseCurl } from "../public/js/curl.js";

test("splits a multi-line command into its parts", () => {
  const request = parseCurl("curl -X POST 'https://a.test/orders?notify=true' \\\n  -H 'Content-Type: application/json' \\\n  -d '{\"sku\":\"KB\"}'");
  assert.equal(request.method, "POST");
  assert.equal(request.url, "https://a.test/orders");
  assert.deepEqual(request.query, [["notify", "true"]]);
  assert.deepEqual(request.headers, [["Content-Type", "application/json"]]);
  assert.deepEqual(echoOf(request).json, { sku: "KB" });
});

test("picks the method from the body when none is given", () => {
  assert.equal(parseCurl("curl https://a.test").method, "GET");
  assert.equal(parseCurl("curl https://a.test -d a=1 -d b=2").method, "POST");
  assert.equal(parseCurl("curl https://a.test -d a=1 -d b=2").body, "a=1&b=2");
});

test("reads attached flags, escapes and shorthand headers", () => {
  const request = parseCurl('curl -XPUT -A agent -sL -o out.json "https://a.test/\\"x\\"" -d "it\'s"');
  assert.equal(request.method, "PUT");
  assert.equal(request.url, 'https://a.test/"x"');
  assert.deepEqual(request.headers, [["User-Agent", "agent"]]);
  assert.equal(request.body, "it's");
});

test("rejects text without a command or a URL", () => {
  assert.equal(parseCurl(""), null);
  assert.equal(parseCurl("wget https://a.test"), null);
  assert.equal(parseCurl("curl -X POST"), null);
  assert.equal(parseCurl("curl 'https://a.test")?.url, "https://a.test");
});

test("marks the source range of every part", () => {
  const text = "curl -H 'A: b' https://a.test";
  const { marks } = parseCurl(text);
  assert.deepEqual(marks.map(({ start, end }) => text.slice(start, end)), ["-H 'A: b'", "https://a.test"]);
});

test("reads combined, long and form options", () => {
  assert.equal(parseCurl("curl -sXPOST https://a.test").method, "POST");
  assert.equal(parseCurl("curl --request=PUT https://a.test").method, "PUT");
  assert.equal(parseCurl("curl -sIL https://a.test").method, "HEAD");
  const form = parseCurl("curl -F name=Rex https://a.test");
  assert.equal(form.method, "POST");
  assert.deepEqual(form.form, [["name", "Rex"]]);
});

test("moves data into the query with --get", () => {
  const request = parseCurl("curl -G https://a.test -d page=1");
  assert.equal(request.method, "GET");
  assert.deepEqual(request.query, [["page", "1"]]);
  assert.equal(request.body, "");
});

test("keeps repeated parameters", () => {
  assert.deepEqual(echoOf(parseCurl("curl 'https://a.test?a=1&a=2&a=3'")).query, { a: ["1", "2", "3"] });
});
