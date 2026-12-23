# Hostile corpus (markdown.test.tsx)

<script>alert(1)</script>

<img src=x onerror=alert(1)>

[x](javascript:alert(1)) and [y](data:text/html,<b>hi</b>) and [v](vbscript:msgbox)

<iframe src="//evil.example"></iframe>

<a href="#" onclick="steal()">z</a>

<style>*{display:none}</style>

&lt;script&gt;still text&lt;/script&gt;

## Heading {#custom-id}

<div style="color:red" id="x" class="y">div</div>

![image](https://example.com/a.png "title")

<details open><summary>s</summary>d</details>

<svg><script>alert(1)</script></svg>

[ref]: javascript:alert(1)

Use [the ref][ref].

<form action="https://evil.example"><input name="q"></form>

`<script>` in code stays text.
