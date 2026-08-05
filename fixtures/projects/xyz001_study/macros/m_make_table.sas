/*----------------------------------------------------------------------------
  Macro    : %make_table
  Purpose  : Render a summary table from a stacked results dataset onto the
             standard shell.
  Params   : data=      the stacked results dataset
             out=       output filename, without extension
             num=       output number for the title block
             title1=    first title line
             title2=    second title line
             pop=       population label
             byvar=     variable defining the panels
             trtvar=    treatment variable across the columns
             trtn=      numeric treatment variable, for column order
             colwidth=  width of each treatment column, in characters
             labwidth=  width of the row-label column
             foot=      study-specific footnote
             pagebreak= Y to break between panels
             orient=    landscape or portrait
  Example  : %make_table(data=work.res, out=t_14_1_01_disp, num=14.1.1,
                         title1=Subject Disposition, pop=All Randomised,
                         byvar=grpord, trtvar=trt01p, trtn=trt01pn);
  ----------------------------------------------------------------------------
  Fourteen parameters is what happens when every new shell needs one more
  knob and nobody goes back. Most callers pass the same eight values, which
  is the sign that a wrapper is overdue.
  ----------------------------------------------------------------------------*/
%macro make_table(data=, out=, num=, title1=, title2=, pop=, byvar=, trtvar=,
                  trtn=, colwidth=14, labwidth=40, foot=, pagebreak=Y,
                  orient=landscape);

   %std_titles(num=&num, text1=&title1, text2=&title2, pop=&pop);
   %std_foot(text=&foot);

   options orientation = &orient;
   ods rtf file = "&root/output/&out..rtf" style = journal;

   proc report data = &data nowd split = "|";
      column &byvar rowlabel &trtvar, result;
      define &byvar   / order noprint;
      define rowlabel / display "" width = &labwidth;
      define &trtvar  / across "" order = internal;
      define result   / display "" width = &colwidth center;
      %if %upcase(&pagebreak) = Y %then %do;
         break after &byvar / page;
      %end;
   run;

   ods rtf close;

%mend make_table;
