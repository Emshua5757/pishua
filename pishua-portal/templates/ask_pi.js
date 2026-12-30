async function askPi() {
  try {
    const res = await fetch("/time", { cache: "no-store" });
    if (!res.ok) return null;
    const text = (await res.text()).trim();
    if (text === "") return null;
    const seconds = Number(text);
    if (!Number.isFinite(seconds) || seconds < 0) return null;
    return Math.floor(seconds);
  } catch {
    return null;
  }
}
