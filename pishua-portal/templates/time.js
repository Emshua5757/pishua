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

let reloading = false;

async function reloadWhenPiAnswers() {
  if (reloading) return;
  reloading = true;
  const seconds = await askPi();
  if (seconds !== null) {
    location.reload();
  } else {
    reloading = false;
  }
}

function update() {
  const left = secondsLeft();
  timeEl.textContent = timeText(left);

  if (left === 0) {
    setTimeout(reloadWhenPiAnswers, 1000);
  }
}

async function correct() {
  const seconds = await askPi();
  if (seconds === null) return;
  startSeconds = seconds;
  startedAt = Date.now();
  if (seconds === 0) {
    location.reload();
    return;
  }
  update();
}

setInterval(update, 1000);
setInterval(correct, 10000);
document.addEventListener("visibilitychange", () => {
  if (!document.hidden) update();
});
