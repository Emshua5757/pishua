async function lookForTime() {
  const seconds = await askPi();
  if (seconds !== null && seconds > 0) {
    location.reload();
  }
}

setInterval(lookForTime, 10000);
