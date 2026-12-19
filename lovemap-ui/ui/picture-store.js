// Web adapter for kg-core's PictureAddress enum (ADR-17).
// Handles `indexed_db` (private browser storage) and `remote_url` (public static assets).
const DB_NAME = 'lovemap_pictures';
const STORE_NAME = 'blobs';

function openPictureDb() {
  return new Promise((resolve, reject) => {
    const req = indexedDB.open(DB_NAME, 1);
    req.onupgradeneeded = () => {
      if (!req.result.objectStoreNames.contains(STORE_NAME)) {
        req.result.createObjectStore(STORE_NAME);
      }
    };
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error);
  });
}

/**
 * Save a browser File/Blob into IndexedDB and return a serialized PictureAddress.
 * @param {File|Blob} file
 * @param {string} [key]
 * @returns {Promise<{ indexed_db: { key: string } }>}
 */
async function savePictureToIndexedDb(file, key = `idb:${crypto.randomUUID()}`) {
  const db = await openPictureDb();
  return new Promise((resolve, reject) => {
    const tx = db.transaction(STORE_NAME, 'readwrite');
    tx.objectStore(STORE_NAME).put(file, key);
    tx.oncomplete = () => resolve({ indexed_db: { key } });
    tx.onerror = () => reject(tx.error);
  });
}

/**
 * Convert a serialized PictureAddress into raw bytes (Uint8Array).
 * @param {object} address
 * @returns {Promise<Uint8Array>}
 */
async function loadPictureBlob(address) {
  if (address?.indexed_db?.key) {
    const db = await openPictureDb();
    const blob = await new Promise((resolve, reject) => {
      const tx = db.transaction(STORE_NAME, 'readonly');
      const req = tx.objectStore(STORE_NAME).get(address.indexed_db.key);
      req.onsuccess = () => resolve(req.result || null);
      req.onerror = () => reject(req.error);
    });
    if (!blob) throw new Error(`Picture not found in IndexedDB: ${address.indexed_db.key}`);
    return new Uint8Array(await blob.arrayBuffer());
  }

  if (address?.remote_url?.url) {
    const resp = await fetch(address.remote_url.url);
    if (!resp.ok) throw new Error(`Failed to fetch picture: ${resp.status}`);
    return new Uint8Array(await resp.arrayBuffer());
  }

  throw new Error('Address not supported by web picture adapter');
}

window.lovemapPictureStore = {
  savePictureToIndexedDb,
  loadPictureBlob,
};
