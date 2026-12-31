async function refreshList() {
  if (document.hidden) return;
  const seconds = await askPi();
  if (seconds !== null) {
    location.reload();
  }
}

setInterval(refreshList, 10000);
document.addEventListener("visibilitychange", refreshList);
