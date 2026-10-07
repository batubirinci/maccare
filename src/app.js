const viewTitles = {
  health: "Sağlık Kontrolü",
  custom: "Özel Temizleme",
  performance: "Performans Optimizasyonu",
  drivers: "Sürücü Güncelleyici",
  software: "Yazılım Güncelleyici",
  cloud: "Bulut Sürücüsü Temizleyicisi",
  smart: "Akıllı Temizlik",
  recuva: "Recuva — dosya kurtarma",
  speccy: "Speccy — sistem bilgisi",
  settings: "Ayarlar",
};

const navigation = document.querySelector("#tool-navigation");
const main = document.querySelector("#main-content");
const initialHealthView = main.innerHTML;
const sidebar = document.querySelector("#sidebar");
const menuToggle = document.querySelector(".menu-toggle");
const menuBackdrop = document.querySelector(".menu-backdrop");
const status = document.querySelector("#app-status");

function closeMobileMenu() {
  sidebar.classList.remove("is-open");
  menuBackdrop.hidden = true;
  menuToggle.setAttribute("aria-expanded", "false");
  menuToggle.setAttribute("aria-label", "Menüyü aç");
}

function selectView(view) {
  const title = viewTitles[view];
  if (!title) return;

  navigation.querySelectorAll("[data-view]").forEach((item) => {
    if (item.dataset.view === view) {
      item.setAttribute("aria-current", "page");
    } else {
      item.removeAttribute("aria-current");
    }
  });

  if (view === "health") {
    main.innerHTML = initialHealthView;
  } else {
    main.innerHTML = `
      <div class="page-heading">
        <div><p class="eyebrow">ARAÇLAR</p><h1>${title}</h1>
          <p class="page-description">Bu araçta örnek cihaz verilerini inceleyebilirsiniz.</p></div>
        <span class="sample-tag">●&nbsp; Örnek çalışma alanı</span>
      </div>
      <section class="placeholder-card" aria-label="${title}">
        <span class="placeholder-icon" aria-hidden="true">✦</span>
        <h2>${title}</h2>
        <p>Bu araç yakında kullanılabilir olacak. Prototip gerçek cihaz verilerine erişmez.</p>
      </section>`;
  }

  document.title = `CCleaner Pro Plus — ${title}`;
  status.textContent = `${title} açıldı.`;
  closeMobileMenu();
  main.focus();
}

navigation.addEventListener("click", (event) => {
  const item = event.target.closest("[data-view]");
  if (item) selectView(item.dataset.view);
});

menuToggle.addEventListener("click", () => {
  const open = sidebar.classList.toggle("is-open");
  menuBackdrop.hidden = !open;
  menuToggle.setAttribute("aria-expanded", String(open));
  menuToggle.setAttribute("aria-label", open ? "Menüyü kapat" : "Menüyü aç");
});

menuBackdrop.addEventListener("click", closeMobileMenu);
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape" && sidebar.classList.contains("is-open")) {
    closeMobileMenu();
    menuToggle.focus();
  }
});

main.addEventListener("click", (event) => {
  if (event.target.closest("#health-scan")) {
    status.textContent = "Örnek sağlık kontrolü hazırlanıyor.";
  }
});
