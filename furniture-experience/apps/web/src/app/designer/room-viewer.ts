import * as THREE from 'three';
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js';
import { GLTFLoader } from 'three/examples/jsm/loaders/GLTFLoader.js';
import { Dimensions } from '../core/catalog.models';
import { PlacedItem, RoomSize, targetSize } from './design.model';

const CM = 0.01; // 1 cm = 0.01 unidades Three.js (solo aquí se convierte)

interface Entry {
  uid: string;
  group: THREE.Group;
  dims: Dimensions;
  outline: THREE.BoxHelper | null;
}

export interface ViewerEvents {
  select(uid: string | null): void;
  move(uid: string, x_cm: number, z_cm: number): void;
}

/** Visor Three.js encapsulado: crea la escena, responde al resize y libera todo en dispose(). */
export class RoomViewer {
  private readonly renderer: THREE.WebGLRenderer;
  private readonly scene = new THREE.Scene();
  private readonly camera = new THREE.PerspectiveCamera(50, 1, 0.1, 100);
  private readonly controls: OrbitControls;
  private readonly raycaster = new THREE.Raycaster();
  private readonly floorPlane = new THREE.Plane(new THREE.Vector3(0, 1, 0), 0);
  private readonly roomGroup = new THREE.Group();
  private readonly itemsGroup = new THREE.Group();
  private readonly entries = new Map<string, Entry>();
  private readonly resizeObserver: ResizeObserver;
  private readonly loader = new GLTFLoader();
  private room: RoomSize = { length_cm: 500, width_cm: 400, height_cm: 260 };
  private selected: string | null = null;
  private dragging: { uid: string; dx: number; dz: number } | null = null;
  private frame = 0;
  private disposed = false;

  constructor(
    private readonly canvas: HTMLCanvasElement,
    private readonly events: ViewerEvents,
  ) {
    this.renderer = new THREE.WebGLRenderer({ canvas, antialias: true });
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    this.scene.background = new THREE.Color(0xf4f1ec);
    this.scene.add(this.roomGroup, this.itemsGroup);
    this.scene.add(new THREE.HemisphereLight(0xffffff, 0xd8d2c8, 1.1));
    const sun = new THREE.DirectionalLight(0xffffff, 1.4);
    sun.position.set(4, 8, 5);
    this.scene.add(sun);

    this.controls = new OrbitControls(this.camera, canvas);
    this.controls.maxPolarAngle = Math.PI / 2 - 0.02;
    this.controls.addEventListener('change', () => this.render());

    canvas.addEventListener('pointerdown', this.onDown);
    canvas.addEventListener('pointermove', this.onMove);
    canvas.addEventListener('pointerup', this.onUp);
    canvas.addEventListener('pointercancel', this.onUp);

    this.resizeObserver = new ResizeObserver(() => this.resize());
    this.resizeObserver.observe(canvas.parentElement ?? canvas);
    this.setRoom(this.room);
    this.perspectiveView();
    this.resize();
  }

  static isWebGLAvailable(): boolean {
    try {
      const c = document.createElement('canvas');
      return !!(c.getContext('webgl2') || c.getContext('webgl'));
    } catch {
      return false;
    }
  }

  setRoom(room: RoomSize): void {
    this.room = room;
    this.disposeTree(this.roomGroup);
    const L = room.length_cm * CM;
    const W = room.width_cm * CM;
    const H = room.height_cm * CM;
    const floor = new THREE.Mesh(
      new THREE.PlaneGeometry(L, W),
      new THREE.MeshStandardMaterial({ color: 0xd9cdb8 }),
    );
    floor.rotation.x = -Math.PI / 2;
    this.roomGroup.add(floor);
    const wallMat = new THREE.MeshStandardMaterial({ color: 0xf8f6f2, side: THREE.DoubleSide });
    const back = new THREE.Mesh(new THREE.PlaneGeometry(L, H), wallMat);
    back.position.set(0, H / 2, -W / 2);
    const left = new THREE.Mesh(new THREE.PlaneGeometry(W, H), wallMat);
    left.rotation.y = Math.PI / 2;
    left.position.set(-L / 2, H / 2, 0);
    this.roomGroup.add(back, left);
    this.render();
  }

  /** Sincroniza la escena con los objetos; devuelve los uid recién creados (para cargar GLB). */
  sync(items: PlacedItem[], dimsOf: (productId: string) => Dimensions | undefined): string[] {
    const created: string[] = [];
    const live = new Set(items.map((i) => i.uid));
    for (const [uid, e] of [...this.entries]) {
      if (!live.has(uid)) this.removeEntry(e);
    }
    for (const item of items) {
      const dims = dimsOf(item.productId);
      if (!dims) continue;
      let e = this.entries.get(item.uid);
      if (!e) {
        e = this.createEntry(item, dims);
        created.push(item.uid);
      }
      e.group.position.set(item.x_cm * CM, 0, item.z_cm * CM);
      e.group.rotation.y = (-item.rotation_deg * Math.PI) / 180;
    }
    this.applySelection();
    this.render();
    return created;
  }

  select(uid: string | null): void {
    this.selected = uid;
    this.applySelection();
    this.render();
  }

  topView(): void {
    const span = Math.max(this.room.length_cm, this.room.width_cm) * CM;
    this.camera.position.set(0, span * 1.6, 0.001);
    this.controls.target.set(0, 0, 0);
    this.controls.update();
    this.render();
  }

  perspectiveView(): void {
    const span = Math.max(this.room.length_cm, this.room.width_cm) * CM;
    this.camera.position.set(span * 0.9, span * 0.8, span * 1.1);
    this.controls.target.set(0, this.room.height_cm * CM * 0.25, 0);
    this.controls.update();
    this.render();
  }

  /**
   * Intenta cargar el GLB; si falla se conserva el placeholder. Un solo factor de escala
   * uniforme (nunca se deforma): el modelo se ajusta a la caja de dimensiones del producto.
   */
  loadModel(uid: string, url: string): Promise<boolean> {
    if (!this.entries.has(uid)) return Promise.resolve(false);
    return new Promise((resolve) => {
      this.loader.load(
        url,
        (gltf) => {
          const cur = this.entries.get(uid);
          const box = new THREE.Box3().setFromObject(gltf.scene);
          const size = box.getSize(new THREE.Vector3());
          if (this.disposed || !cur || size.x <= 0 || size.y <= 0 || size.z <= 0) {
            this.disposeTree(gltf.scene);
            return resolve(false);
          }
          const t = targetSize(cur.dims);
          const k = Math.min((t.x * CM) / size.x, (t.y * CM) / size.y, (t.z * CM) / size.z);
          gltf.scene.scale.setScalar(k);
          const b2 = new THREE.Box3().setFromObject(gltf.scene);
          const c = b2.getCenter(new THREE.Vector3());
          gltf.scene.position.set(-c.x, -b2.min.y, -c.z);
          for (const child of [...cur.group.children]) {
            cur.group.remove(child);
            this.disposeTree(child);
          }
          cur.group.add(gltf.scene);
          this.applySelection();
          this.render();
          resolve(true);
        },
        undefined,
        () => resolve(false),
      );
    });
  }

  dispose(): void {
    if (this.disposed) return;
    this.disposed = true;
    cancelAnimationFrame(this.frame);
    this.resizeObserver.disconnect();
    this.canvas.removeEventListener('pointerdown', this.onDown);
    this.canvas.removeEventListener('pointermove', this.onMove);
    this.canvas.removeEventListener('pointerup', this.onUp);
    this.canvas.removeEventListener('pointercancel', this.onUp);
    this.controls.dispose();
    for (const e of this.entries.values()) e.outline?.dispose();
    this.disposeTree(this.roomGroup);
    this.disposeTree(this.itemsGroup);
    this.entries.clear();
    this.renderer.dispose();
    this.renderer.forceContextLoss();
  }

  // --- internos ---

  private createEntry(item: PlacedItem, dims: Dimensions): Entry {
    const group = new THREE.Group();
    group.userData['uid'] = item.uid;
    group.add(this.placeholder(targetSize(dims)));
    const entry: Entry = { uid: item.uid, group, dims, outline: null };
    this.entries.set(item.uid, entry);
    this.itemsGroup.add(group);
    return entry;
  }

  /** Placeholder geométrico temporal (caja con las dimensiones del producto); origen en la base. */
  private placeholder(s: { x: number; y: number; z: number }): THREE.Object3D {
    const geo = new THREE.BoxGeometry(s.x * CM, s.y * CM, s.z * CM);
    geo.translate(0, (s.y * CM) / 2, 0);
    const mesh = new THREE.Mesh(
      geo,
      new THREE.MeshStandardMaterial({ color: 0xb59f84, roughness: 0.8 }),
    );
    mesh.userData['placeholder'] = true;
    return mesh;
  }

  private removeEntry(e: Entry): void {
    if (e.outline) {
      this.scene.remove(e.outline);
      e.outline.dispose();
    }
    this.itemsGroup.remove(e.group);
    this.disposeTree(e.group);
    this.entries.delete(e.uid);
  }

  private applySelection(): void {
    for (const e of this.entries.values()) {
      if (e.outline) {
        this.scene.remove(e.outline);
        e.outline.dispose();
        e.outline = null;
      }
      if (e.uid === this.selected) {
        e.group.updateMatrixWorld(true);
        e.outline = new THREE.BoxHelper(e.group, 0xc2410c);
        this.scene.add(e.outline);
      }
    }
  }

  private pointer(ev: PointerEvent): THREE.Vector2 {
    const r = this.canvas.getBoundingClientRect();
    return new THREE.Vector2(
      ((ev.clientX - r.left) / r.width) * 2 - 1,
      -((ev.clientY - r.top) / r.height) * 2 + 1,
    );
  }

  private floorPoint(ev: PointerEvent): THREE.Vector3 | null {
    this.raycaster.setFromCamera(this.pointer(ev), this.camera);
    return this.raycaster.ray.intersectPlane(this.floorPlane, new THREE.Vector3());
  }

  private readonly onDown = (ev: PointerEvent): void => {
    this.raycaster.setFromCamera(this.pointer(ev), this.camera);
    const hits = this.raycaster.intersectObjects(this.itemsGroup.children, true);
    let uid: string | null = null;
    if (hits.length) {
      let o: THREE.Object3D | null = hits[0].object;
      while (o && !o.userData['uid']) o = o.parent;
      uid = (o?.userData['uid'] as string | undefined) ?? null;
    }
    this.select(uid);
    this.events.select(uid);
    const e = uid ? this.entries.get(uid) : undefined;
    const p = e ? this.floorPoint(ev) : null;
    if (uid && e && p) {
      this.dragging = { uid, dx: e.group.position.x - p.x, dz: e.group.position.z - p.z };
      this.controls.enabled = false;
      this.canvas.setPointerCapture(ev.pointerId);
    }
  };

  private readonly onMove = (ev: PointerEvent): void => {
    if (!this.dragging) return;
    const p = this.floorPoint(ev);
    if (!p) return;
    this.events.move(
      this.dragging.uid,
      Math.round((p.x + this.dragging.dx) / CM),
      Math.round((p.z + this.dragging.dz) / CM),
    );
  };

  private readonly onUp = (ev: PointerEvent): void => {
    if (!this.dragging) return;
    this.dragging = null;
    this.controls.enabled = true;
    if (this.canvas.hasPointerCapture(ev.pointerId))
      this.canvas.releasePointerCapture(ev.pointerId);
  };

  private resize(): void {
    const parent = this.canvas.parentElement ?? this.canvas;
    const w = Math.max(parent.clientWidth, 1);
    const h = Math.max(parent.clientHeight, 1);
    this.renderer.setSize(w, h, false);
    this.camera.aspect = w / h;
    this.camera.updateProjectionMatrix();
    this.render();
  }

  private render(): void {
    if (this.disposed) return;
    for (const e of this.entries.values()) e.outline?.update();
    this.renderer.render(this.scene, this.camera);
  }

  private disposeTree(root: THREE.Object3D): void {
    root.traverse((o) => {
      const m = o as THREE.Mesh;
      if (m.geometry) m.geometry.dispose();
      const mat = m.material as THREE.Material | THREE.Material[] | undefined;
      if (Array.isArray(mat)) mat.forEach((x) => this.disposeMaterial(x));
      else if (mat) this.disposeMaterial(mat);
    });
    root.clear();
  }

  private disposeMaterial(m: THREE.Material): void {
    for (const v of Object.values(m)) {
      if (v instanceof THREE.Texture) v.dispose();
    }
    m.dispose();
  }
}
