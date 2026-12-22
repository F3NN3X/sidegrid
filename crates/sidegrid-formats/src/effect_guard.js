// The first module an effect is run with: it runs before the effect's own code and keeps the built-ins the harness needs, so
// nothing the effect changes afterwards (a prototype, a global) can change what the harness does or says.
const proto = Object.getPrototypeOf(() => {});
const uncurry = proto.bind.bind(proto.call);
// The one thing the engine's own answer depends on and the effect could change: JSON asks every object for toJSON.
for (const shared of [Object.prototype, Array.prototype]) Object.defineProperty(shared, 'toJSON', { value: undefined, writable: false, configurable: false });
// A new property on Array.prototype would be seen by every array the harness makes.
Object.preventExtensions(Array.prototype);
// How long a list of numbers is, is asked of what all of them share.
Object.freeze(Object.getPrototypeOf(Float32Array.prototype));
Object.freeze(Float32Array.prototype);
export const K = Object.freeze({
  Arr: Array,
  Floats: Float32Array,
  Prox: Proxy,
  Err: Error,
  Num: Number,
  Str: String,
  create: Object.create,
  freeze: Object.freeze,
  isArray: Array.isArray,
  hasOwn: uncurry(Object.prototype.hasOwnProperty),
  indexOf: uncurry(String.prototype.indexOf),
  slice: uncurry(String.prototype.slice),
  charCodeAt: uncurry(String.prototype.charCodeAt),
  fromCharCode: String.fromCharCode,
  floor: Math.floor,
  ceil: Math.ceil,
  max: Math.max,
  min: Math.min,
  abs: Math.abs,
  hypot: Math.hypot,
  cos: Math.cos,
  sin: Math.sin,
  PI: Math.PI,
  Inf: Infinity,
});
