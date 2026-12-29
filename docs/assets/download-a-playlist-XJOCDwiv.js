const e={html:`<p>A playlist with 80 videos is 80 times copy, paste, and wait. It also works with one link.</p>
<p>As always, only download what you have the right to. Your own channel, for example, or a course with a free license.</p>
<h2 id="with-odddownloader">With OddDownloader</h2>
<ol>
<li>Copy the link of the playlist, not of one video in it.</li>
<li>Paste it into <a href="/odd-downloader/downloads/">OddDownloader</a>. After a moment you see everything in it.</li>
<li>Untick what you don&#39;t want. For long lists it&#39;s faster to type the numbers, such as 1-5, 8.</li>
<li>Choose a size, or only the sound, and press the button.</li>
</ol>
<p><picture><source media="(prefers-reduced-motion: reduce)" srcset="/odd-downloader/assets/site/list-still.webp" /><img src="/odd-downloader/assets/site/list.webp" alt="Picking videos from a playlist in OddDownloader" width="1200" height="800" loading="lazy" decoding="async" /></picture></p>
<p>The videos go into a folder with the name of the playlist, numbered in their order. If you&#39;d rather have them all in one place, turn that off in settings under <strong>Downloading</strong>.</p>
<p>If you copied the link of a video that is part of a playlist, you get that video. Choose <strong>Show the whole list</strong> to see the rest.</p>
<h3 id="later-when-there-are-new-videos">Later, when there are new videos</h3>
<p>Paste the same link again. What you already have is not ticked, so you only get the new ones.</p>
<p>Or let OddDownloader do that. Tick <strong>From now on, also get new videos of this list</strong> before you download. While it is open, it looks every 6 hours.</p>
<p><picture><source media="(prefers-reduced-motion: reduce)" srcset="/odd-downloader/assets/site/again-still.webp" /><img src="/odd-downloader/assets/site/again.webp" alt="OddDownloader leaves out a video that is already there" width="1200" height="800" loading="lazy" decoding="async" /></picture></p>
<h2 id="with-a-command">With a command</h2>
<p>yt-dlp does the same in a terminal. The first line takes the whole list, the second one only some of it:</p>
<ul>
<li><code>yt-dlp &quot;LINK&quot;</code></li>
<li><code>yt-dlp -I 1-5,8 &quot;LINK&quot;</code></li>
</ul>
<p>Add <code>--download-archive have.txt</code> and it writes down what it has, and skips that next time.</p>
<h2 id="go-easy-on-the-site">Go easy on the site</h2>
<p>Hundreds of videos in a row look like a robot, and some sites answer by refusing everything for a while. Two at the same time is a good number. If a site says it got too many requests, wait an hour. More at once makes it worse.</p>
<h2 id="questions">Questions</h2>
<h3 id="how-much-space-do-i-need">How much space do I need?</h3>
<p>As a rough guide, an hour in 1080p is often between 1 and 2 GB. An hour of sound is around 60 MB. OddDownloader shows the size of a single video before you download it.</p>
<h3 id="what-happens-when-one-video-in-the-list-is-private">What happens when one video in the list is private?</h3>
<p>It is marked with the reason, and the others go on.</p>
<footer class="sources"><h2 id="sources">Sources</h2>
<ul>
<li><a href="https://github.com/yt-dlp/yt-dlp#video-selection" target="_blank" rel="noopener noreferrer">yt-dlp: choosing videos of a list</a></li>
</ul>
</footer>`};export{e as default};
