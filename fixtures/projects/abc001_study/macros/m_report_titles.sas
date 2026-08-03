/*---------------------------------------------------------------------------
  m_report_titles.sas — bottom of the reporting include chain (level 4).

  STATUS: not executed in SAS. Hand-written; reading-validated only.
  ---------------------------------------------------------------------------*/

%macro std_titles(title2=, title3=, pop=Safety Population);
   title1 justify=left  "Protocol &protocol"
          justify=right "Page ^{thispage} of ^{lastpage}";
   title2 justify=center "&title2";
   %if %length(&title3) %then %do;
      title3 justify=center "&title3";
   %end;
   title4 justify=center "&pop";
%mend std_titles;

%macro std_footnotes(extra=);
   footnote1 justify=left "Data cut-off: &dcut";
   footnote2 justify=left "Percentages are based on the number of subjects "
                          "in each treatment group.";
   %if %length(&extra) %then %do;
      footnote3 justify=left "&extra";
   %end;
%mend std_footnotes;
