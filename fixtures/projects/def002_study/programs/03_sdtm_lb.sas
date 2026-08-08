/****************************************************************************/
/* 03_sdtm_lb.sas                                                            */
/* Labs. RAW.LABS1..RAW.LABS3 -> SDTM.LB.                                    */
/*                                                                            */
/* The lab panels arrive as one raw dataset per panel, and the list of       */
/* panels to read is generated rather than written out - the same trick      */
/* found in a real PHUSE program (%macro/%mend nested inside the SET/MERGE   */
/* statement itself, called immediately, closed by a literal semicolon).     */
/* The macro layer runs before Base SAS is parsed and does not respect its   */
/* statement boundaries, so this does not end the statement it sits inside.  */
/****************************************************************************/

%let num_panels = 3;

data sdtm.lb;
	set
	%macro __panels;
		%do i = 1 %to &num_panels;
			raw.labs&i.
		%end;
	%mend __panels;
	%__panels;
	;

	usubjid = catx("-", "DEF-002", strip(subjid));
	lbtestcd = strip(testcd);
	lbstresn = input(result, best12.);
run;

proc sort data=sdtm.lb;
	by usubjid lbtestcd;
run;

/* Redefined and reused a second time in the same file - real code does not
   define this kind of helper once and stop; every panel-merging step gets
   its own copy of the same shape. */
data work.lb_shift;
	merge
	%macro __panels;
		%do i = 1 %to &num_panels;
			work.shift&i.
		%end;
	%mend __panels;
	%__panels;
	;
	by usubjid;
run;
