const t={html:`<p>yt-dlp is the free program behind most video downloaders, ours included. It has no window. You type what you want, which looks harder than it is.</p>
<h2 id="install-it">Install it</h2>
<ul>
<li><strong>Windows:</strong> <code>winget install yt-dlp</code></li>
<li><strong>Mac:</strong> <code>brew install yt-dlp</code>, if you use <a href="https://brew.sh/" target="_blank" rel="noopener noreferrer">Homebrew</a></li>
<li><strong>Linux:</strong> your software manager has it, but often an old one. The <a href="https://github.com/yt-dlp/yt-dlp/wiki/Installation" target="_blank" rel="noopener noreferrer">page of yt-dlp</a> shows how to get the newest.</li>
</ul>
<p>You also want FFmpeg, which joins picture and sound, and for some sites Deno. The ways above can bring them along.</p>
<h2 id="the-commands">The commands</h2>
<p>Put the link in quotes, because many links have a <code>&amp;</code> in them that a terminal takes for something else.</p>
<div class="wide"><table>
<thead>
<tr>
<th>What you want</th>
<th>Command</th>
</tr>
</thead>
<tbody><tr>
<td>The best video there is</td>
<td><code>yt-dlp &quot;LINK&quot;</code></td>
</tr>
<tr>
<td>An MP4 that plays everywhere</td>
<td><code>yt-dlp -t mp4 &quot;LINK&quot;</code></td>
</tr>
<tr>
<td>At most 720p</td>
<td><code>yt-dlp -S res:720 &quot;LINK&quot;</code></td>
</tr>
<tr>
<td>Only the sound, as MP3</td>
<td><code>yt-dlp -t mp3 &quot;LINK&quot;</code></td>
</tr>
<tr>
<td>See which formats there are</td>
<td><code>yt-dlp -F &quot;LINK&quot;</code></td>
</tr>
<tr>
<td>Videos 1 to 5 of a playlist</td>
<td><code>yt-dlp -I 1-5 &quot;LINK&quot;</code></td>
</tr>
<tr>
<td>Skip what you already have</td>
<td><code>yt-dlp --download-archive have.txt &quot;LINK&quot;</code></td>
</tr>
<tr>
<td>Only a part</td>
<td><code>yt-dlp --download-sections &quot;*1:20-2:05&quot; &quot;LINK&quot;</code></td>
</tr>
<tr>
<td>With English subtitles</td>
<td><code>yt-dlp --embed-subs --sub-langs en &quot;LINK&quot;</code></td>
</tr>
<tr>
<td>Update yt-dlp</td>
<td><code>yt-dlp -U</code></td>
</tr>
</tbody></table></div>
<p>The file lands in the folder your terminal is in. <code>-P &quot;~/Downloads&quot;</code> puts it somewhere else. If you installed yt-dlp with winget or Homebrew, update it with them too.</p>
<h2 id="if-something-fails">If something fails</h2>
<p>Update first. Sites change all the time, and an old yt-dlp is the most common reason for an error. <a href="/odd-downloader/blog/why-video-downloads-fail/">The other reasons</a> have their own page.</p>
<h2 id="the-same-with-a-window">The same with a window</h2>
<p>If you&#39;d rather click, <a href="/odd-downloader/downloads/">OddDownloader</a> puts a window around yt-dlp. It gets yt-dlp, FFmpeg, and Deno for you, and keeps them up to date. It also has a command of its own that needs less typing:</p>
<p><picture><source media="(prefers-reduced-motion: reduce)" srcset="/odd-downloader/assets/site/commands-still.webp" /><img src="/odd-downloader/assets/site/commands.webp" alt="The command line of OddDownloader" width="1200" height="800" loading="lazy" decoding="async" /></picture></p>
<p>There are other windows too. We <a href="/odd-downloader/blog/yt-dlp-with-a-window/">compared them</a>.</p>
<footer class="sources"><h2 id="sources">Sources</h2>
<ul>
<li><a href="https://github.com/yt-dlp/yt-dlp#usage-and-options" target="_blank" rel="noopener noreferrer">yt-dlp: all options</a></li>
<li><a href="https://github.com/yt-dlp/yt-dlp/wiki/Installation" target="_blank" rel="noopener noreferrer">yt-dlp: installation</a></li>
</ul>
</footer>`};export{t as default};
