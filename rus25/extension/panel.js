// Los accesos anteriores ahora usan el panel y diario comunes.
location.replace('lote.html?tab='+Number(new URL(location.href).searchParams.get('tab')));
