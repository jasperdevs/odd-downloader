const e={html:`<p>The talk you need is 12 minutes long, and the recording of the day is seven hours. You don&#39;t have to download all of it and cut it afterwards.</p>
<h2 id="by-time">By time</h2>
<ol>
<li>Open <a href="/odd-downloader/downloads/">OddDownloader</a>, turn off <strong>Auto</strong>, and paste the link.</li>
<li>Choose <strong>Only a part</strong>.</li>
<li>Type when it starts and when it ends, such as 1:20:00 and 1:32:30.</li>
<li>Press <strong>Download</strong>.</li>
</ol>
<p>Leave out the start to begin at the beginning, or the end to go on until the end.</p>
<h2 id="by-chapter">By chapter</h2>
<p>If the video has chapters, they are listed below the times. Tick the ones you want.</p>
<p><picture><source media="(prefers-reduced-motion: reduce)" srcset="/odd-downloader/assets/site/part-still.webp" /><img src="/odd-downloader/assets/site/part.webp" alt="Choosing chapters of a video in OddDownloader" width="1200" height="800" loading="lazy" decoding="async" /></picture></p>
<h2 id="why-the-cut-takes-a-moment">Why the cut takes a moment</h2>
<p>A video is made of a full picture every few seconds, and only the changes in between. To start in the middle of such a stretch, the frames around the cut have to be made again. That&#39;s why a part can take longer than you&#39;d think for its size.</p>
<h2 id="with-a-command">With a command</h2>
<ul>
<li><code>odddownloader LINK --from 1:20:00 --to 1:32:30</code></li>
<li><code>odddownloader LINK --chapter &quot;Questions&quot;</code></li>
</ul>
<p>With yt-dlp by itself it is <code>yt-dlp --download-sections &quot;*1:20:00-1:32:30&quot; LINK</code>. It needs FFmpeg for that.</p>
<h2 id="questions">Questions</h2>
<h3 id="can-i-get-only-the-sound-of-a-part">Can I get only the sound of a part?</h3>
<p>Yes. Choose <strong>Audio</strong> first, then <strong>Only a part</strong>.</p>
<h3 id="does-this-work-with-a-live-stream">Does this work with a live stream?</h3>
<p>Not while it&#39;s live. OddDownloader records a live stream from now on, until it is over or you press <strong>Stop</strong>. For a part of it, wait until the site has the whole recording.</p>
<footer class="sources"><h2 id="sources">Sources</h2>
<ul>
<li><a href="https://github.com/yt-dlp/yt-dlp#download-options" target="_blank" rel="noopener noreferrer">yt-dlp: download options</a></li>
</ul>
</footer>`};export{e as default};
