// Fixed demonstration findings. None of these values come from the host device.
export const healthFindings = [
  {
    id: "privacy", name: "Gizlilik", count: 12, size: "24 MB",
    description: "Tarayıcı izleri ve gizlilik verileri",
    details: ["Örnek tarama geçmişi", "Örnek oturum izleri"],
  },
  {
    id: "space", name: "Alan", count: 38, size: "186 MB",
    description: "Gereksiz örnek dosyalar",
    details: ["Örnek geçici dosyalar", "Örnek küçük resim önbelleği"],
  },
  {
    id: "speed", name: "Hız", count: 3, size: "0 MB",
    description: "Başlangıç ve arka plan önerileri",
    details: ["Örnek başlangıç uygulaması", "Örnek arka plan uygulaması"],
  },
  {
    id: "security", name: "Güvenlik", count: 2, size: "0 MB",
    description: "Güncellik önerileri",
    details: ["Örnek yazılım güncellemesi", "Örnek güvenlik ayarı"],
  },
];

export const cleanGroups = [
  {
    name: "Tarayıcı",
    categories: [
      { id: "browser-cache", name: "Tarayıcı önbelleği", count: 24, size: "74 MB", items: ["Örnek önbellek girdileri", "Örnek resim dosyaları"] },
      { id: "browser-cookies", name: "Çerezler", count: 8, size: "2 MB", items: ["Örnek oturum çerezleri"] },
    ],
  },
  {
    name: "Sistem",
    categories: [
      { id: "system-temp", name: "Geçici sistem dosyaları", count: 16, size: "96 MB", items: ["Örnek geçici klasör girdileri"] },
    ],
  },
  {
    name: "Uygulamalar",
    categories: [
      { id: "app-cache", name: "Uygulama önbelleği", count: 11, size: "48 MB", items: ["Örnek uygulama önbelleği girdileri"] },
    ],
  },
];

export const retainedCookies = ["example.com", "support.ccleaner.com"];
