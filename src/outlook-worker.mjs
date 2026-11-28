import { PublicClientApplication } from '@azure/msal-node';
import lockfile from 'proper-lockfile';
import { createCipheriv, createDecipheriv, createHash, randomBytes } from 'node:crypto';
import { mkdir, readFile, rename, writeFile } from 'node:fs/promises';
import { homedir } from 'node:os';
import { join } from 'node:path';

const scopes = ['Mail.Read', 'Mail.Send'];
const graph = 'https://graph.microsoft.com/v1.0';

async function run({ op, address, to, subject, text }) {
  const clientId = process.env.OUTLOOK_CLIENT_ID;
  if (!clientId) throw Error('Set OUTLOOK_CLIENT_ID to your registered personal-account application ID.');
  const keyHex = process.env.OUTLOOK_CACHE_KEY || '';
  if (!/^[0-9a-f]{64}$/i.test(keyHex)) throw Error('OUTLOOK_CACHE_KEY must contain 32 random bytes in hex.');
  const key = Buffer.from(keyHex, 'hex');
  if (typeof address !== 'string' || !/^[^@\s]+@outlook\.com$/i.test(address)) throw Error('Expected an outlook.com address.');
  address = address.toLowerCase();
  const home = process.env.LITE_BROWSER_HOME || join(homedir(), '.lite-browser');
  const dir = join(home, 'outlook', createHash('sha256').update(clientId + ':' + address).digest('hex'));
  await mkdir(dir, { recursive: true, mode: 0o700 });
  const unlock = await lockfile.lock(dir, { retries: 5 });
  try {
    const file = join(dir, 'cache');
    const app = new PublicClientApplication({ auth: { clientId, authority: 'https://login.microsoftonline.com/consumers' } });
    const cache = app.getTokenCache();
    try {
      const data = await readFile(file);
      const decipher = createDecipheriv('aes-256-gcm', key, data.subarray(0, 12));
      decipher.setAuthTag(data.subarray(12, 28));
      cache.deserialize(Buffer.concat([decipher.update(data.subarray(28)), decipher.final()]).toString());
    } catch (err) { if (err.code !== 'ENOENT') throw Error('Cannot decrypt or read Outlook cache. Check the configured key.'); }
    const account = (await cache.getAllAccounts()).find(a => a.username.toLowerCase() === address);
    if (!account && op !== 'login') throw Error('Run the Outlook login command first.');
    const auth = op === 'login'
      ? await app.acquireTokenByDeviceCode({ scopes, deviceCodeCallback: info => console.error(info.message) })
      : await app.acquireTokenSilent({ scopes, account });
    if (auth?.account?.username.toLowerCase() !== address) throw Error('Signed-in address differs from the requested mailbox.');
    const iv = randomBytes(12);
    const cipher = createCipheriv('aes-256-gcm', key, iv);
    const encrypted = Buffer.concat([cipher.update(cache.serialize(), 'utf8'), cipher.final()]);
    const temp = join(dir, 'cache-' + randomBytes(8).toString('hex'));
    await writeFile(temp, Buffer.concat([iv, cipher.getAuthTag(), encrypted]), { mode: 0o600, flag: 'wx' });
    await rename(temp, file);
    const headers = { Authorization: 'Bearer ' + auth.accessToken };
    if (op === 'send') {
      const message = { subject, body: { contentType: 'Text', content: text }, toRecipients: [{ emailAddress: { address: to } }] };
      const res = await fetch(graph + '/me/sendMail', { method: 'POST', headers: { ...headers, 'Content-Type': 'application/json' }, body: JSON.stringify({ message }), redirect: 'error', signal: AbortSignal.timeout(30000) });
      if (res.status !== 202) throw Error('Graph sendMail returned HTTP ' + res.status);
      return { accepted: true, from: address, to };
    }
    const query = '/me/mailFolders/inbox/messages?$top=20&$orderby=receivedDateTime%20desc&$select=id,from,toRecipients,subject,receivedDateTime,body';
    const res = await fetch(graph + query, { headers: { ...headers, Prefer: 'outlook.body-content-type="text"' }, redirect: 'error', signal: AbortSignal.timeout(30000) });
    if (!res.ok) throw Error('Graph inbox returned HTTP ' + res.status);
    if (op === 'login') return { connected: address };
    return (await res.json()).value.map(m => ({ id: m.id, from: m.from?.emailAddress?.address || '', to: m.toRecipients.map(r => r.emailAddress.address), subject: m.subject, date: m.receivedDateTime, text: m.body?.content || '' }));
  } finally { await unlock(); }
}

try {
  let input;
  if (process.argv[2] === 'login') input = { op: 'login', address: process.argv[3] };
  else { let data = ''; for await (const chunk of process.stdin) data += chunk; input = JSON.parse(data); }
  console.log(JSON.stringify(await run(input)));
} catch (err) {
  console.error(err.errorCode || err.message);
  process.exitCode = 1;
}
