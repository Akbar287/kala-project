// Mencoba image sebelum diterbitkan: `node deploy/coba.mjs http://alamat`. Halamannya harus terbuka, dan lobi
// harus bisa membuat ruang lewat Caddy.
const [address] = process.argv.slice(2);
const reach = (left) => fetch(address).catch(async (error) => {
  if (left === 0) throw error;
  await new Promise((resolve) => setTimeout(resolve, 500));
  return reach(left - 1);
});
const page = await reach(20);
if (!page.ok || !(await page.text()).includes('id="menu"')) throw new Error(`halaman: ${page.status}`);

const lobby = new WebSocket(`${address.replace(/^http/, 'ws')}/ws/lobby`);
const answer = await new Promise((resolve, reject) => {
  setTimeout(() => reject(new Error('lobi tidak menjawab dalam 10 detik')), 10_000).unref();
  lobby.addEventListener('error', () => reject(new Error('lobi menolak sambungan')));
  lobby.addEventListener('message', ({ data }) => resolve(JSON.parse(data)));
  lobby.addEventListener('open', () => {
    lobby.send(JSON.stringify({ type: 'create', build: '1', name: 'Uji', nation: '' }));
  });
});
lobby.close();
if (answer.type !== 'room') throw new Error(`lobi: ${JSON.stringify(answer)}`);
console.log('halaman dan lobi menjawab');
