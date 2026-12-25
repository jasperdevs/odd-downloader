const o={html:`<p>You want only the sound of a video, and there are three buttons. Here is what they mean, in short:</p>
<ul>
<li><strong>MP3</strong> plays on everything, even on an old car radio.</li>
<li><strong>M4A</strong> is a little better at the same size, and plays on nearly everything.</li>
<li><strong>Original</strong> is exactly what the site has, without converting anything. It&#39;s the best there is.</li>
</ul>
<h2 id="why-the-original-is-the-best">Why the original is the best</h2>
<p>The sound on a site is already compressed, usually as AAC or Opus. Each time you turn it into another format, a little gets lost. You will rarely hear it, but it never gets better either.</p>
<p>That is also why &quot;MP3 320&quot; can&#39;t improve anything. A big file made from a small one has the quality of the small one.</p>
<h2 id="which-one-for-what">Which one for what</h2>
<div class="wide"><table>
<thead>
<tr>
<th>You want to listen on</th>
<th>Take</th>
</tr>
</thead>
<tbody><tr>
<td>A computer or an Android phone</td>
<td>Original</td>
</tr>
<tr>
<td>An iPhone, or a Mac&#39;s Music app</td>
<td>M4A</td>
</tr>
<tr>
<td>A car radio, an old player, or you don&#39;t know</td>
<td>MP3</td>
</tr>
</tbody></table></div>
<p>If the site has AAC, M4A is the original in a box that players know, so nothing is converted.</p>
<h2 id="how-to-do-it">How to do it</h2>
<ol>
<li>Paste the link into <a href="/odd-downloader/downloads/">OddDownloader</a>.</li>
<li>Choose <strong>Audio</strong>.</li>
<li>Pick a format and press <strong>Download</strong>.</li>
</ol>
<p><picture><source media="(prefers-reduced-motion: reduce)" srcset="/odd-downloader/assets/site/sound-still.webp" /><img src="/odd-downloader/assets/site/sound.webp" alt="Choosing only the sound in OddDownloader" width="1200" height="800" loading="lazy" decoding="async" /></picture></p>
<p>The title, the author, and the picture go into the file, so your music player shows them. Do you only want one song of a long concert? You can also <a href="/odd-downloader/blog/download-part-of-a-video/">download only a part</a>.</p>
<p>With a command it is <code>odd-downloader LINK --audio mp3</code>, or <code>yt-dlp -x --audio-format mp3 LINK</code> with yt-dlp by itself.</p>
<p>Only download music you have the right to. Many musicians sell theirs, and that is the best quality of all.</p>
<footer class="sources"><h2 id="sources">Sources</h2>
<ul>
<li><a href="https://developer.mozilla.org/en-US/docs/Web/Media/Guides/Formats/Audio_codecs" target="_blank" rel="noopener noreferrer">MDN: audio formats on the web</a></li>
<li><a href="https://github.com/yt-dlp/yt-dlp#post-processing-options" target="_blank" rel="noopener noreferrer">yt-dlp: options for sound</a></li>
</ul>
</footer>`};export{o as default};
