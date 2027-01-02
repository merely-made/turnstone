// The trusted frame owns the component runtime and its narrowly scoped
// offline cache. Only the selected windows cross into it. The live editor
// in the main application remains the only place an edit can be applied.
export async function reviewNote(payload, owner) {
  const dialog = document.createElement('dialog');
  dialog.setAttribute('aria-label', 'Review a notebook edit');
  dialog.style.cssText = 'width:min(48rem,95vw);padding:0;border:0;border-radius:12px;background:#10232b;color:white';
  const frame = document.createElement('iframe');
  frame.title = 'One-use notebook edit';
  frame.style.cssText = 'display:block;width:100%;height:min(43rem,89vh);border:0';
  const ready = Promise.withResolvers();
  frame.onload = () => ready.resolve();
  frame.onerror = () => ready.reject(Error('Could not load the local authoring package'));
  frame.src = new URL('./pkg/authoring/index.html', import.meta.url);
  dialog.addEventListener('cancel', e => {
    e.preventDefault();
    frame.contentWindow?.cancelNoteEdit?.();
  });
  dialog.append(frame);
  document.body.append(dialog);
  const timer = setTimeout(() => ready.reject(Error('Notebook tool did not load')), 15000);
  try {
    dialog.showModal();
    await ready.promise;
    if (typeof frame.contentWindow.reviewNote !== 'function') throw Error('The notebook tools are not installed');
    return await frame.contentWindow.reviewNote(payload, owner);
  } finally {
    clearTimeout(timer);
    dialog.close();
    dialog.remove();
  }
}
