const e={html:`<p>It worked yesterday, and today there&#39;s an error. That&#39;s normal for video downloaders, and it&#39;s usually not your fault. These are the reasons, the most common one first.</p>
<h2 id="the-site-has-changed">The site has changed</h2>
<p>Sites change how their pages work all the time. A downloader then doesn&#39;t find the video anymore, until somebody fixes it. With yt-dlp, which most free downloaders use, that often takes only days.</p>
<p><strong>What to do:</strong> update. <a href="/odd-downloader/downloads/">OddDownloader</a> looks for a newer yt-dlp by itself when a site stops working. With yt-dlp by itself, run <code>yt-dlp -U</code>.</p>
<h2 id="403-the-site-refused-the-download">403: the site refused the download</h2>
<p>The site knows the video, but doesn&#39;t give it to you. Often the address of the video was only good for a short time.</p>
<p><strong>What to do:</strong> try again. If it keeps happening, update as above.</p>
<h2 id="429-too-many-requests">429: too many requests</h2>
<p>You, or somebody with the same internet connection, asked for too much.</p>
<p><strong>What to do:</strong> wait an hour, and then download fewer at the same time. Trying again right away makes the wait longer.</p>
<h2 id="you-have-to-sign-in">You have to sign in</h2>
<p>The video is private, for members, or for adults. Open the link in a private window of your browser. If you can&#39;t see the video there, a downloader can&#39;t either.</p>
<p><strong>What to do:</strong> if you are allowed to see it, OddDownloader can use the sign-in of your browser. It&#39;s off until you turn it on. Some sites close accounts that download a lot, so use one you could do without.</p>
<h2 id="it-s-gone-or-not-for-your-country">It&#39;s gone, or not for your country</h2>
<p><strong>What to do:</strong> nothing, sadly. Ask the person who made it.</p>
<h2 id="copy-protection">Copy protection</h2>
<p>Films and series from streaming services are encrypted. OddDownloader doesn&#39;t get around that, and tells you so.</p>
<h2 id="how-to-see-which-one-it-is">How to see which one it is</h2>
<p>Many downloaders show a long text in English and code. OddDownloader says it in one sentence, with what you can do. The original message is behind <strong>Show details</strong>, for when you want to report it.</p>
<p><picture><source media="(prefers-reduced-motion: reduce)" srcset="/odd-downloader/assets/site/failed-still.webp" /><img src="/odd-downloader/assets/site/failed.webp" alt="An error in OddDownloader, with the reason and the details" width="1200" height="800" loading="lazy" decoding="async" /></picture></p>
<h2 id="questions">Questions</h2>
<h3 id="does-a-vpn-help">Does a VPN help?</h3>
<p>Sometimes it makes things worse. Many sites trust the addresses of VPNs less, and answer them with an error sooner.</p>
<h3 id="why-does-it-work-in-the-browser-but-not-in-the-downloader">Why does it work in the browser, but not in the downloader?</h3>
<p>Your browser is signed in and runs the page&#39;s scripts. A downloader has to find the video without all of that.</p>
<footer class="sources"><h2 id="sources">Sources</h2>
<ul>
<li><a href="https://github.com/yt-dlp/yt-dlp/wiki/FAQ" target="_blank" rel="noopener noreferrer">yt-dlp: common problems</a></li>
<li><a href="https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Status/403" target="_blank" rel="noopener noreferrer">MDN: 403</a> and <a href="https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Status/429" target="_blank" rel="noopener noreferrer">429</a></li>
</ul>
</footer>`};export{e as default};
