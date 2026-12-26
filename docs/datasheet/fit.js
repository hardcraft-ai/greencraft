// Marks every page whose content runs into its footer or past the page (the page hides overflow, so print cuts it
// silently). check.sh loads the page headless and reads <body data-fit>: "ok" or the numbers of the pages that overflow.
addEventListener('load', () => {
  const bad = [];
  document.querySelectorAll('.page').forEach((p, i) => {
    const foot = p.querySelector('.foot');
    const limit = (foot ? foot.getBoundingClientRect().top : p.getBoundingClientRect().bottom) - 1;
    let low = 0;
    p.querySelectorAll(':scope > *:not(.foot), :scope > * *').forEach(e => {
      if (e.closest('.foot')) return;
      const r = e.getBoundingClientRect();
      if (r.height > 0) low = Math.max(low, r.bottom);
    });
    if (low > limit) bad.push(`${i + 1}:${Math.round((low - limit) / 3.78)}mm`);
  });
  document.body.dataset.fit = bad.length ? bad.join(' ') : 'ok';
  document.body.dataset.pages = document.querySelectorAll('.page').length;
});
