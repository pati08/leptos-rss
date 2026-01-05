// notifications.js
self.addEventListener("install", event => {
  self.skipWaiting();
});

self.addEventListener("activate", event => {
  clients.claim();
});

self.addEventListener("message", event => {
  const { title, options } = event.data;
  self.registration.showNotification(title, options);
});
