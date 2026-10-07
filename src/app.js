import { cleanGroups, healthFindings, retainedCookies } from "./data/mock-device.js";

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
const healthSelection = new Set(healthFindings.map(({ id }) => id));
const cleanSelection = new Set(cleanGroups.flatMap(({ categories }) => categories.map(({ id }) => id)));
let scanTimer;

function pageHeading(title, description) {
  return `<div class="page-heading"><div><p class="eyebrow">ÖRNEK VERİ</p><h1>${title}</h1>
    <p class="page-description">${description}</p></div>
    <span class="sample-tag">●&nbsp; Örnek çalışma alanı</span></div>`;
}

function demoNotice() {
  return `<p class="disclaimer">Bu prototip yalnızca örnek veri kullanır. Cihazınız taranmaz veya değiştirilmez.</p>`;
}

function announce(message) {
  status.textContent = message;
}

function stopScan() {
  if (scanTimer !== undefined) {
    window.clearInterval(scanTimer);
    scanTimer = undefined;
  }
}

function renderHealthProgress(step) {
  const phases = ["Gizlilik", "Alan", "Hız", "Güvenlik"];
  main.innerHTML = `${pageHeading("Sağlık Kontrolü", "Dört alanda örnek tarama yürütülüyor.")}
    <section class="flow-panel" aria-label="Tarama ilerlemesi">
      <h2>Örnek tarama sürüyor</h2><p>${phases[step]} taranıyor · ${step + 1}/4 aşama</p>
      <progress aria-label="Sağlık taraması" value="${step + 1}" max="4"></progress>
      <div class="flow-actions"><button type="button" class="secondary-button" data-action="cancel-scan">Taramayı iptal et</button></div>
    </section>${demoNotice()}`;
  announce(`${phases[step]} taranıyor. ${step + 1}/4 aşama.`);
}

function startHealthScan() {
  stopScan();
  let step = 0;
  renderHealthProgress(step);
  scanTimer = window.setInterval(() => {
    step += 1;
    if (step === 4) {
      stopScan();
      renderHealthReview();
      announce("Örnek sağlık taraması tamamlandı. Sonuçları gözden geçirin.");
      return;
    }
    renderHealthProgress(step);
  }, 350);
}

function renderHealthReview() {
  const cards = healthFindings.map((finding) => `
    <div class="flow-row" role="group" aria-label="${finding.name}">
      <div class="flow-row-main"><label><input type="checkbox" data-health="${finding.id}" ${healthSelection.has(finding.id) ? "checked" : ""}> ${finding.name}</label>
        <span>${finding.count} öğe · ${finding.size}</span></div>
      <p>${finding.description}</p>
      <button type="button" class="text-button" data-detail="${finding.id}" aria-expanded="false" aria-controls="health-detail-${finding.id}">${finding.name} ayrıntılarını göster</button>
      <ul id="health-detail-${finding.id}" hidden>${finding.details.map((detail) => `<li>${detail}</li>`).join("")}</ul>
    </div>`).join("");
  main.innerHTML = `${pageHeading("Sağlık Kontrolü", "Örnek bulguları inceleyin ve işlem yapılacak alanları seçin.")}
    <section class="flow-panel"><h2>Tarama sonuçları</h2><p>Dört alandaki örnek bulgular:</p>
      <div class="flow-list">${cards}</div>
      <div class="flow-actions"><button type="button" class="action-button" data-action="optimize" ${healthSelection.size ? "" : "disabled"}>Seçilenleri optimize et</button>
        <button type="button" class="secondary-button" data-action="restart-health">Yeniden tara</button></div>
    </section>${demoNotice()}`;
}

function renderHealthResult() {
  const selected = healthFindings.filter(({ id }) => healthSelection.has(id));
  main.innerHTML = `${pageHeading("Sağlık Kontrolü", "Örnek optimizasyon sonucu")}
    <section class="flow-panel flow-result" role="region" aria-label="Optimizasyon sonucu">
      <h2>Örnek işlem tamamlandı</h2><p>${selected.length} alan için örnek optimizasyon tamamlandı. Gerçek cihaz verileri değişmedi.</p>
      <ul>${selected.map(({ name, description }) => `<li><strong>${name}:</strong> ${description} için örnek değişiklik gösterildi.</li>`).join("")}</ul>
      <button type="button" class="secondary-button" data-action="restart-health">Yeniden tara</button>
    </section>${demoNotice()}`;
  announce("Örnek optimizasyon tamamlandı. Cihazınız değiştirilmedi.");
}

function selectedCleanCategories() {
  return cleanGroups.flatMap(({ categories }) => categories).filter(({ id }) => cleanSelection.has(id));
}

function renderCustomSelection() {
  const groups = cleanGroups.map(({ name, categories }) => `
    <fieldset class="flow-group"><legend>${name}</legend>
      ${categories.map((category) => `<label class="flow-choice"><input type="checkbox" data-clean="${category.id}" ${cleanSelection.has(category.id) ? "checked" : ""}> ${category.name}</label>`).join("")}
    </fieldset>`).join("");
  main.innerHTML = `${pageHeading("Özel Temizleme", "Analiz edilecek örnek kategorileri seçin.")}
    <section class="flow-panel"><h2>Kategori seçimi</h2><div class="flow-groups">${groups}</div>
      <div class="flow-actions"><button type="button" class="action-button" data-action="analyze" ${cleanSelection.size ? "" : "disabled"}>Analiz et</button></div>
    </section>${demoNotice()}`;
}

function retainedCookieNote() {
  return `<div class="flow-exclusion"><h3>Saklanan çerezler</h3><p>${retainedCookies.join(", ")} izin listesinde; temizliğe dahil edilmez.</p></div>`;
}

function renderCustomAnalysis() {
  const selected = selectedCleanCategories();
  const rows = selected.map(({ name, count, size, items }) => `<li class="flow-row"><strong>${name}</strong><span>${count} öğe · ${size}</span>
    <ul>${items.map((item) => `<li>${item}</li>`).join("")}</ul></li>`).join("");
  main.innerHTML = `${pageHeading("Özel Temizleme", "Örnek analiz sonuçlarını temizlemeden önce gözden geçirin.")}
    <section class="flow-panel" role="region" aria-label="Analiz sonuçları"><h2>Analiz sonuçları</h2>
      <p>${selected.length} kategori seçildi. Aşağıdaki öğeler yalnızca örnektir.</p><ul class="flow-list">${rows}</ul>
      ${retainedCookieNote()}
      <div class="flow-actions"><button type="button" class="action-button" data-action="clean">Temizlemeyi çalıştır</button>
        <button type="button" class="secondary-button" data-action="review-clean">Seçimi değiştir</button></div>
    </section>${demoNotice()}`;
  announce("Örnek analiz tamamlandı. Temizlenecek kategorileri gözden geçirin.");
}

function renderCustomResult() {
  const selected = selectedCleanCategories();
  const count = selected.reduce((total, { count: itemCount }) => total + itemCount, 0);
  main.innerHTML = `${pageHeading("Özel Temizleme", "Örnek temizlik sonucu")}
    <section class="flow-panel flow-result" role="region" aria-label="Temizlik sonucu">
      <h2>Örnek işlem tamamlandı</h2><p>${selected.length} kategoride ${count} örnek öğe işlendi. Gerçek dosyalar silinmedi.</p>
      ${retainedCookieNote().replace("izin listesinde; temizliğe dahil edilmez", "izin listesinde korundu")}
      <button type="button" class="secondary-button" data-action="review-clean">Yeni analiz</button>
    </section>${demoNotice()}`;
  announce("Örnek temizlik tamamlandı. Gerçek dosyalar değiştirilmedi.");
}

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
  stopScan();

  navigation.querySelectorAll("[data-view]").forEach((item) => {
    if (item.dataset.view === view) {
      item.setAttribute("aria-current", "page");
    } else {
      item.removeAttribute("aria-current");
    }
  });

  if (view === "health") {
    main.innerHTML = initialHealthView;
  } else if (view === "custom") {
    renderCustomSelection();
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
  announce(`${title} açıldı.`);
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
    startHealthScan();
    return;
  }
  const action = event.target.closest("[data-action]")?.dataset.action;
  if (action === "cancel-scan") {
    stopScan();
    main.innerHTML = initialHealthView;
    announce("Örnek sağlık taraması iptal edildi.");
  } else if (action === "restart-health") {
    healthSelection.clear();
    healthFindings.forEach(({ id }) => healthSelection.add(id));
    startHealthScan();
  } else if (action === "optimize") {
    renderHealthResult();
  } else if (action === "analyze") {
    renderCustomAnalysis();
  } else if (action === "review-clean") {
    renderCustomSelection();
  } else if (action === "clean") {
    renderCustomResult();
  }

  const detailButton = event.target.closest("[data-detail]");
  if (detailButton) {
    const expanded = detailButton.getAttribute("aria-expanded") === "true";
    detailButton.setAttribute("aria-expanded", String(!expanded));
    document.getElementById(`health-detail-${detailButton.dataset.detail}`).hidden = expanded;
    detailButton.textContent = `${healthFindings.find(({ id }) => id === detailButton.dataset.detail).name} ayrıntılarını ${expanded ? "göster" : "gizle"}`;
  }
});

main.addEventListener("change", (event) => {
  if (event.target.matches("[data-health]")) {
    const { health } = event.target.dataset;
    if (event.target.checked) healthSelection.add(health);
    else healthSelection.delete(health);
    main.querySelector('[data-action="optimize"]').disabled = healthSelection.size === 0;
  }
  if (event.target.matches("[data-clean]")) {
    const { clean } = event.target.dataset;
    if (event.target.checked) cleanSelection.add(clean);
    else cleanSelection.delete(clean);
    main.querySelector('[data-action="analyze"]').disabled = cleanSelection.size === 0;
  }
});
