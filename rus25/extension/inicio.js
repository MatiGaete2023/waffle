chrome.action.onClicked.addListener(async tab=>{
  if(!tab.url?.startsWith('https://familia.pjud.cl/SITFAWEB/')){
    await chrome.action.setBadgeText({tabId:tab.id,text:'RUS'});
    return;
  }
  await chrome.action.setBadgeText({tabId:tab.id,text:''});
  const url=chrome.runtime.getURL('lote.html')+'?tab='+tab.id;
  const prior=(await chrome.tabs.query({})).find(t=>t.url===url);
  if(prior) await chrome.windows.update(prior.windowId,{focused:true});
  else await chrome.windows.create({type:'popup',url,width:1000,height:880});
});
