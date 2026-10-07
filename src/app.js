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
const workspace = document.querySelector(".workspace");
const menuToggle = document.querySelector(".menu-toggle");
const menuBackdrop = document.querySelector(".menu-backdrop");
const status = document.querySelector("#app-status");
const mobileViewport = window.matchMedia("(max-width: 700px)");

function closeMobileMenu() {
  sidebar.classList.remove("is-open");
  sidebar.inert = mobileViewport.matches;
  sidebar.setAttribute("aria-hidden", String(mobileViewport.matches));
  workspace.inert = false;
  workspace.setAttribute("aria-hidden", "false");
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
  if (sidebar.classList.contains("is-open")) {
    closeMobileMenu();
    menuToggle.focus();
    return;
  }

  sidebar.inert = false;
  sidebar.setAttribute("aria-hidden", "false");
  sidebar.classList.add("is-open");
  menuBackdrop.hidden = false;
  menuToggle.setAttribute("aria-expanded", "true");
  menuToggle.setAttribute("aria-label", "Menüyü kapat");
  navigation.querySelector("[data-view]").focus();
  workspace.inert = true;
  workspace.setAttribute("aria-hidden", "true");
});

menuBackdrop.addEventListener("click", () => {
  closeMobileMenu();
  menuToggle.focus();
});
document.addEventListener("keydown", (event) => {
  if (!sidebar.classList.contains("is-open")) return;

  if (event.key === "Escape") {
    closeMobileMenu();
    menuToggle.focus();
    return;
  }

  if (event.key === "Tab") {
    const menuItems = navigation.querySelectorAll("[data-view]");
    const firstItem = menuItems[0];
    const lastItem = menuItems[menuItems.length - 1];
    if (event.shiftKey && document.activeElement === firstItem) {
      event.preventDefault();
      lastItem.focus();
    } else if (!event.shiftKey && document.activeElement === lastItem) {
      event.preventDefault();
      firstItem.focus();
    }
  }
});

mobileViewport.addEventListener("change", closeMobileMenu);
sidebar.inert = mobileViewport.matches;
sidebar.setAttribute("aria-hidden", String(mobileViewport.matches));

main.addEventListener("click", (event) => {
  if (event.target.closest("#health-scan")) {
    status.textContent = "Örnek sağlık kontrolü hazırlanıyor.";
  }
});
