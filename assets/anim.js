(() => {
  const $ = (s, c = document) => [...c.querySelectorAll(s)];
  const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;

  const io = new IntersectionObserver(es => es.forEach(e => {
    if (!e.isIntersecting) return;
    const el = e.target;
    io.unobserve(el);
    if (el.dataset.count) return count(el);
    el.classList.add("in");
  }), { threshold: 0.12 });
  $("[data-reveal],[data-count]").forEach(el => io.observe(el));

  function count(el) {
    const to = +el.dataset.count, t0 = performance.now();
    (function step(t) {
      const p = calm ? 1 : Math.max(0, Math.min((t - t0) / 1600, 1));
      el.textContent = Math.round(to * (1 - (1 - p) ** 3));
      if (p < 1) requestAnimationFrame(step);
    })(t0);
  }

  const nav = document.querySelector(".nav"), bar = document.querySelector(".progress");
  const onScroll = () => {
    nav?.classList.toggle("scrolled", scrollY > 30);
    if (bar) bar.style.width = (scrollY / (document.documentElement.scrollHeight - innerHeight)) * 100 + "%";
    if (!calm) $("[data-parallax]").forEach(el => el.style.translate = `0 ${scrollY * el.dataset.parallax}px`);
  };
  addEventListener("scroll", onScroll, { passive: true });
  onScroll();

  const menu = document.querySelector(".menu"), list = document.querySelector(".nav ul");
  menu?.addEventListener("click", () => menu.setAttribute("aria-expanded", list.classList.toggle("open")));
  list?.addEventListener("click", () => list.classList.remove("open"));

  // inclinación 3D
  if (!calm && matchMedia("(hover:hover)").matches) $("[data-tilt]").forEach(el => {
    el.addEventListener("pointermove", e => {
      const r = el.getBoundingClientRect();
      const x = (e.clientX - r.left) / r.width - .5, y = (e.clientY - r.top) / r.height - .5;
      el.style.transform = `perspective(900px) rotateY(${x * 8}deg) rotateX(${-y * 8}deg)`;
    });
    el.addEventListener("pointerleave", () => el.style.transform = "");
  });

  // pestañas y filtros: <div data-tabs="#lista"> con botones data-f
  $("[data-tabs]").forEach(group => group.addEventListener("click", e => {
    const b = e.target.closest("[data-f]");
    if (!b) return;
    $("[data-f]", group).forEach(x => x.classList.toggle("on", x === b));
    $(group.dataset.tabs + " [data-cat]").forEach(item => {
      const show = b.dataset.f === "all" || item.dataset.cat === b.dataset.f;
      item.hidden = !show;
      if (show && !calm) item.animate([{ opacity: 0, transform: "translateY(24px)" }, { opacity: 1, transform: "none" }], 450);
    });
  }));

  // formularios de demostración: no envían datos
  let timer;
  const toast = document.createElement("div");
  toast.className = "toast";
  toast.setAttribute("role", "status");
  document.body.append(toast);
  const say = msg => {
    toast.textContent = msg;
    toast.classList.add("show");
    clearTimeout(timer);
    timer = setTimeout(() => toast.classList.remove("show"), 3800);
  };
  $("form").forEach(f => f.addEventListener("submit", e => {
    e.preventDefault();
    say("Demo: en una web real, esta solicitud llegaría al negocio.");
    f.reset();
  }));
  $("[data-demo]").forEach(b => b.addEventListener("click", e => {
    e.preventDefault();
    say("Demo: este botón abriría el WhatsApp del negocio.");
  }));
})();
