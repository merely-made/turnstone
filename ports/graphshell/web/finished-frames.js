// Firefox can show a WebGPU canvas before the GPU has finished drawing it, which leaves part of it black.
// So each frame is drawn beside the canvas, and copied over once it is done.
const SPARE = 3;

export function showFinishedFrames() {
  const context = globalThis.GPUCanvasContext?.prototype;
  if (!context) return;
  const { configure, unconfigure, getCurrentTexture } = context;
  const held = new WeakMap();
  const drop = (canvas) => {
    held.get(canvas)?.free.splice(0).forEach((texture) => texture.destroy());
    held.delete(canvas);
  };
  context.configure = function (options) {
    drop(this);
    const usage = options.usage ?? GPUTextureUsage.RENDER_ATTACHMENT;
    configure.call(this, { ...options, usage: usage | GPUTextureUsage.COPY_DST });
    held.set(this, { options, usage, free: [], asked: 0, shown: 0 });
  };
  context.unconfigure = function () {
    drop(this);
    unconfigure.call(this);
  };
  context.getCurrentTexture = function () {
    const frame = held.get(this);
    if (!frame) return getCurrentTexture.call(this);
    if (frame.current) return frame.current;
    const { device, format, viewFormats = [] } = frame.options;
    const { width, height } = this.canvas;
    let texture = frame.free.pop();
    if (texture && (texture.width !== width || texture.height !== height)) {
      texture.destroy();
      texture = null;
    }
    texture ??= device.createTexture({ size: [width, height], format, viewFormats,
      usage: frame.usage | GPUTextureUsage.COPY_SRC });
    frame.current = texture;
    const turn = frame.asked += 1;
    queueMicrotask(async () => {
      frame.current = null;
      await device.queue.onSubmittedWorkDone().catch(() => {});
      if (held.get(this) === frame && turn > frame.shown && this.canvas.width === width && this.canvas.height === height) {
        frame.shown = turn;
        const copy = device.createCommandEncoder();
        copy.copyTextureToTexture({ texture }, { texture: getCurrentTexture.call(this) }, [width, height]);
        device.queue.submit([copy.finish()]);
      }
      if (held.get(this) === frame && frame.free.length < SPARE) frame.free.push(texture);
      else texture.destroy();
    });
    return texture;
  };
}
