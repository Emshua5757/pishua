const timeEl = document.getElementById("time");
let startSeconds = Number(timeEl.dataset.seconds);
let startedAt = Date.now();

function timeText(totalSecs) {
  const hours = Math.floor(totalSecs / 3600);
  const minutes = Math.floor((totalSecs % 3600) / 60);

  if (hours === 0 && minutes === 0) return `${totalSecs} sec`;
  if (hours === 0) return `${minutes} min`;
  if (minutes === 0) return `${hours} hr`;
  return `${hours} hr ${minutes} min`;
}

function secondsLeft() {
  const passed = Math.floor((Date.now() - startedAt) / 1000);
  return Math.max(0, startSeconds - passed);
}

let timer = null;

function update() {
  const left = secondsLeft();
  timeEl.textContent = timeText(left);

  if (left === 0) {
    clearInterval(timer);
    setTimeout(() => location.reload(), 1000);
  }
}

async function correct() {
  const seconds = await askPi();
  if (seconds === null) return;
  startSeconds = seconds;
  startedAt = Date.now();
  update();
}

timer = setInterval(update, 1000);
setInterval(correct, 10000);
document.addEventListener("visibilitychange", () => {
  if (!document.hidden) update();
});
