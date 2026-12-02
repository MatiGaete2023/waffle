chrome.action.onClicked.addListener(async tab => {
  if (!tab.id || !tab.url?.startsWith("https://familia.pjud.cl/")) {
    await chrome.tabs.create({url:"https://familia.pjud.cl/SITFAWEB/jsp/Login/LoginB4.jsp"});
    return;
  }
  await chrome.tabs.create({url:chrome.runtime.getURL("conexion.html")+"?tab="+tab.id});
});
chrome.runtime.onConnect.addListener(port => {
  if (port.name !== "flow-keepalive") return;
  port.onMessage.addListener(() => { try { port.postMessage({ok:true}); } catch (_) {} });
});
