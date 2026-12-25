const e={html:`<p>You have the file, but your TV says it can&#39;t play it. Or you hear the sound and see nothing. The file is most likely fine. It&#39;s in a format your player doesn&#39;t know.</p>
<h2 id="a-file-has-two-formats">A file has two formats</h2>
<p>MP4 is only the box. Inside are a picture and a sound, each in a format of its own. Two MP4 files can look the same in a folder, and only one of them plays.</p>
<div class="wide"><table>
<thead>
<tr>
<th>Picture</th>
<th>Plays on</th>
</tr>
</thead>
<tbody><tr>
<td>H.264</td>
<td>Nearly everything of the last fifteen years</td>
</tr>
<tr>
<td>VP9</td>
<td>Browsers, newer TVs, most Android phones</td>
</tr>
<tr>
<td>HEVC (H.265)</td>
<td>Newer phones, TVs, and Macs. Windows may need an extension</td>
</tr>
<tr>
<td>AV1</td>
<td>Recent phones, TVs, and graphics cards</td>
</tr>
</tbody></table></div>
<div class="wide"><table>
<thead>
<tr>
<th>Sound</th>
<th>Plays on</th>
</tr>
</thead>
<tbody><tr>
<td>AAC</td>
<td>Nearly everything</td>
</tr>
<tr>
<td>MP3</td>
<td>Everything</td>
</tr>
<tr>
<td>Opus</td>
<td>Browsers, Android, and newer players. Many car radios and TVs don&#39;t</td>
</tr>
</tbody></table></div>
<p>So why isn&#39;t everything H.264? Because the newer formats need less data for the same picture. That&#39;s why many sites only have 1440p and 4K in VP9 or AV1.</p>
<h2 id="fix-1-use-another-player">Fix 1: use another player</h2>
<p><a href="https://www.videolan.org/vlc/" target="_blank" rel="noopener noreferrer">VLC</a> and <a href="https://mpv.io/" target="_blank" rel="noopener noreferrer">mpv</a> are free and bring all of these formats with them. If the video only has to play on your computer, you&#39;re done.</p>
<h2 id="fix-2-get-it-in-a-format-that-plays">Fix 2: get it in a format that plays</h2>
<p>This is better for a TV, a phone, or a video editor. When you paste a link into <a href="/odd-downloader/downloads/">OddDownloader</a>, it picks H.264 with AAC if the site has that. If you choose a size that only exists in a newer format, you see a note before you download.</p>
<p>If you already have the file, download the video again in 1080p or less.</p>
<h2 id="fix-3-convert-it">Fix 3: convert it</h2>
<p><a href="https://handbrake.fr/" target="_blank" rel="noopener noreferrer">HandBrake</a> turns nearly any video into H.264. That takes a while and loses a little quality, so try the other two first.</p>
<h2 id="questions">Questions</h2>
<h3 id="why-does-the-video-have-no-sound">Why does the video have no sound?</h3>
<p>Some sites keep picture and sound apart, and a downloader has to join them. If it can&#39;t, you get one without the other. OddDownloader does this for you with FFmpeg.</p>
<h3 id="why-does-it-stutter">Why does it stutter?</h3>
<p>Then the format is known, but your device has no chip for it and has to work hard. That&#39;s common with AV1 on older computers. A smaller size or H.264 helps.</p>
<footer class="sources"><h2 id="sources">Sources</h2>
<ul>
<li><a href="https://developer.mozilla.org/en-US/docs/Web/Media/Guides/Formats/Video_codecs" target="_blank" rel="noopener noreferrer">MDN: video formats on the web</a></li>
<li><a href="https://developer.mozilla.org/en-US/docs/Web/Media/Guides/Formats/Audio_codecs" target="_blank" rel="noopener noreferrer">MDN: audio formats on the web</a></li>
</ul>
</footer>`};export{e as default};
