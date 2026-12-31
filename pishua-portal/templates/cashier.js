const pricesForm = document.getElementById("prices");

function wait() {
  pricesForm.classList.add("waiting");
}

function ready() {
  pricesForm.classList.remove("waiting");
}

function sendOnce(event) {
  if (pricesForm.classList.contains("waiting")) {
    event.preventDefault();
    return;
  }
  wait();
}

if (pricesForm) {
  wait();
  setTimeout(ready, 1000);
  pricesForm.addEventListener("submit", sendOnce);
}
