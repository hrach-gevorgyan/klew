/*---------------------------------------------------------------------------
  m_report.sas — output wrappers. Level 2 of the reporting chain.

  Every table and listing in this study is produced through %export_table or
  %export_listing, so the deliverable names live in the callers, not here.

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

%include "macros/m_report_style.sas";

/* Produces one RTF table from a prepared display dataset. */
%macro export_table(ds=, file=, title2=, title3=, pop=Safety Population);
   %style_open(dest=rtf, file=&file);
   %std_titles(title2=&title2, title3=&title3, pop=&pop);
   %std_footnotes();

   proc report data=&ds nowd missing
        style(header)=[background=white borderbottomwidth=1pt];
      columns _all_;
   run;

   %style_close(dest=rtf);
%mend export_table;

/* Produces one RTF listing. Landscape, repeating headers. */
%macro export_listing(ds=, file=, title2=, by=);
   %style_open(dest=rtf, file=&file);
   %std_titles(title2=&title2, pop=Safety Population);
   %std_footnotes(extra=Listing sorted by &by..);

   proc report data=&ds nowd missing headline headskip;
      columns _all_;
   run;

   %style_close(dest=rtf);
%mend export_listing;

/* A dataset transfer for the statistician, outside the RTF pipeline. */
%macro export_transfer(ds=, file=);
   proc export data=&ds outfile="&outpath./transfer/&file..csv"
        dbms=csv replace;
   run;
%mend export_transfer;

/* Rounds and formats n (%) into one display string, the single most-copied
   fragment in clinical reporting. */
%macro npct(n=, big=, out=disp, dp=1);
   length &out $16;
   if &big > 0 and not missing(&n) then
      &out = cats(put(&n, best.), " (", put(100 * &n / &big, 5.&dp), "%)");
   else if &n = 0 then &out = "0";
   else &out = "";
%mend npct;
