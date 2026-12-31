const POSTMAN_MB = 641;
const REQUESTOR_MB = 37;
const WIDE = { postman: 41, requestor: 6, between: 4 };
const NARROW = { postman: 24, requestor: 5, between: 2 };
const NARROW_WIDTH = 640;
const FILL = 0.84;
const CORNER = 0.2;
const GRAVITY = 0.0042;
const BOUNCE = 0.28;
const STAGGER_MS = 1.6;
const PUSH_RADIUS = 3.6;
const PUSH_STRENGTH = 0.11;
const SPRING = 0.02;
const FRICTION = 0.86;
const FRAME_MS = 1000 / 60;
const MAX_FRAMES_PER_STEP = 3;
const RESTING = 0.002;

const canvas = document.querySelector("[data-pile]");
const labels = document.querySelector(".pile-labels");
const context = canvas.getContext("2d");
const pointer = { x: Infinity, y: Infinity };
let blocks = [];
let layout = {};
let colors = {};
let started = false;
let running = false;
let clock = 0;
let previous = 0;

function stack(count, columns, firstColumn, rows, ours) {
  return Array.from({ length: count }, (_, index) => {
    const homeX = firstColumn + (index % columns);
    const homeY = rows - 1 - Math.floor(index / columns);
    return { homeX, homeY, x: homeX, y: homeY, speedX: 0, speedY: 0, ours, landed: true, release: 0 };
  });
}

function measure() {
  const width = canvas.clientWidth;
  const shape = width < NARROW_WIDTH ? NARROW : WIDE;
  const columns = shape.postman + shape.between + shape.requestor;
  const rows = Math.ceil(POSTMAN_MB / shape.postman);
  const cell = width / columns;
  const ratio = window.devicePixelRatio || 1;
  canvas.width = Math.round(width * ratio);
  canvas.height = Math.round(rows * cell * ratio);
  canvas.style.height = `${rows * cell}px`;
  const oursAt = shape.postman + shape.between;
  layout = { width, cell, rows, ratio };
  labels.style.setProperty("--ours-left", `${(oursAt / columns) * 100}%`);
  blocks = [
    ...stack(POSTMAN_MB, shape.postman, 0, rows, false),
    ...stack(REQUESTOR_MB, shape.requestor, oursAt, rows, true),
  ];
}

function readColors() {
  const style = getComputedStyle(document.documentElement);
  colors = { theirs: style.getPropertyValue("--block"), ours: style.getPropertyValue("--accent") };
}

function draw() {
  const size = layout.cell * layout.ratio;
  context.clearRect(0, 0, canvas.width, canvas.height);
  for (const ours of [false, true]) {
    context.fillStyle = ours ? colors.ours : colors.theirs;
    context.beginPath();
    for (const block of blocks) {
      if (block.ours === ours) context.roundRect(block.x * size, block.y * size, size * FILL, size * FILL, size * CORNER);
    }
    context.fill();
  }
}

function fall(block, frames) {
  if (clock < block.release) return true;
  block.speedY += GRAVITY * layout.rows * frames;
  block.y += block.speedY * frames;
  if (block.y < block.homeY) return true;
  block.y = block.homeY;
  block.speedY *= -BOUNCE;
  block.landed = Math.abs(block.speedY) < GRAVITY * layout.rows * 2;
  if (block.landed) block.speedY = 0;
  return !block.landed;
}

function push(block, frames) {
  const awayX = block.x - pointer.x;
  const awayY = block.y - pointer.y;
  const distance = Math.hypot(awayX, awayY) || 1;
  if (distance >= PUSH_RADIUS) return;
  const force = (1 - distance / PUSH_RADIUS) * PUSH_STRENGTH * frames;
  block.speedX += (awayX / distance) * force;
  block.speedY += (awayY / distance) * force;
}

function settle(block, frames) {
  push(block, frames);
  block.speedX = (block.speedX + (block.homeX - block.x) * SPRING * frames) * FRICTION ** frames;
  block.speedY = (block.speedY + (block.homeY - block.y) * SPRING * frames) * FRICTION ** frames;
  block.x += block.speedX * frames;
  block.y += block.speedY * frames;
  const offset = Math.abs(block.homeX - block.x) + Math.abs(block.homeY - block.y);
  if (offset + Math.abs(block.speedX) + Math.abs(block.speedY) > RESTING) return true;
  Object.assign(block, { x: block.homeX, y: block.homeY, speedX: 0, speedY: 0 });
  return false;
}

function step(now) {
  const elapsed = Math.min(now - previous, FRAME_MS * MAX_FRAMES_PER_STEP);
  previous = now;
  clock += elapsed;
  const frames = elapsed / FRAME_MS;
  let moving = false;
  for (const block of blocks) {
    const stillMoving = block.landed ? settle(block, frames) : fall(block, frames);
    moving ||= stillMoving;
  }
  draw();
  running = moving;
  if (moving) requestAnimationFrame(step);
}

function run() {
  if (running) return;
  running = true;
  previous = performance.now();
  requestAnimationFrame(step);
}

function lift() {
  blocks.forEach((block, index) => {
    const order = block.ours ? index - POSTMAN_MB : index;
    Object.assign(block, { y: -2 - Math.random() * 3, landed: false, release: order * STAGGER_MS + Math.random() * 160 });
  });
  draw();
}

function followPointer(event) {
  const box = canvas.getBoundingClientRect();
  pointer.x = (event.clientX - box.left) / layout.cell;
  pointer.y = (event.clientY - box.top) / layout.cell;
  if (started) run();
}

function releasePointer() {
  pointer.x = Infinity;
  pointer.y = Infinity;
}

function dropWhenVisible() {
  lift();
  const observer = new IntersectionObserver(([entry]) => {
    if (!entry.isIntersecting) return;
    observer.disconnect();
    started = true;
    run();
  }, { threshold: 0.35 });
  observer.observe(canvas);
  canvas.addEventListener("pointermove", followPointer);
  canvas.addEventListener("pointerleave", releasePointer);
}

export function setUpPile(reducedMotion) {
  readColors();
  measure();
  draw();
  if (!reducedMotion) dropWhenVisible();
  document.documentElement.addEventListener("themechange", () => { readColors(); draw(); });
  new ResizeObserver(() => {
    if (canvas.clientWidth === layout.width) return;
    measure();
    if (!started && !reducedMotion) lift();
    else draw();
  }).observe(canvas);
}
